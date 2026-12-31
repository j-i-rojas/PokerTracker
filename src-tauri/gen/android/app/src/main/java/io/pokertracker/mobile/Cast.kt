package io.pokertracker.mobile

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.edit
import androidx.mediarouter.app.MediaRouteChooserDialog
import androidx.mediarouter.media.MediaRouter
import com.google.android.gms.cast.framework.CastContext
import com.google.android.gms.cast.framework.CastOptions
import com.google.android.gms.cast.framework.CastSession
import com.google.android.gms.cast.framework.OptionsProvider
import com.google.android.gms.cast.framework.SessionManagerListener
import com.google.android.gms.cast.framework.SessionProvider
import com.google.android.gms.cast.framework.media.CastMediaOptions
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import org.json.JSONObject

private const val TAG = "Cast"
private const val NAMESPACE = "urn:x-cast:io.pokertracker"

/** From Android 17 on, an app sees no TV without it. */
private const val NEARBY = "android.permission.ACCESS_LOCAL_NETWORK"
private const val NEARBY_FROM = 37

/** How often the lost TV is looked at. */
private const val LOOK_MS = 1_000L

/**
 * How long the lost TV must be in sight before what it announces is believed. At first
 * that can be what it showed earlier.
 */
private const val BELIEVE_MS = 8_000L

/** How long connecting to a TV that is there may take. */
private const val CONNECT_MS = 20_000L

/** How long the TV's page may take to say whose cast it shows. */
private const val ANSWER_MS = 10_000L

/** The TV's page closes after this long without a phone. `tv/cast.js` says so too. */
private const val PAGE_LIVES_MS = 4 * 60 * 60 * 1_000L

/** Google's library makes this by its name, which is in the manifest. */
class CastSetup : OptionsProvider {
  override fun getCastOptions(context: Context): CastOptions =
    CastOptions.Builder()
      .setReceiverApplicationId(BuildConfig.CAST_APP_ID)
      // The clock goes on without the phone. Only Stop closes the page.
      .setStopReceiverApplicationWhenEndingSession(false)
      // `Cast` goes back by itself, once it knows that the TV still shows its cast.
      .setEnableReconnectionService(false)
      .setResumeSavedSession(false)
      // Nothing is played, so there is nothing to control from outside the app.
      .setCastMediaOptions(
        CastMediaOptions.Builder()
          .setMediaSessionEnabled(false)
          .setNotificationOptions(null)
          .build()
      )
      .build()

  override fun getAdditionalSessionProviders(context: Context): List<SessionProvider>? = null
}

/**
 * Shows the TV's page with Google Cast, and gives it what the app's page says. It knows
 * nothing of poker. `ui/src/cast.rs` calls it, and hears of changes through
 * `window.castChanged`.
 */
class Cast(private val activity: AppCompatActivity, private val webView: WebView) {
  /** The TV that has our cast, until Stop or until it is someone else's. */
  private data class Tv(val route: String, val name: String, val cast: String)

  private val saved = activity.getSharedPreferences("cast", Context.MODE_PRIVATE)
  private val handler = Handler(Looper.getMainLooper())
  private val isAvailable = safely {
    GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(activity) ==
      ConnectionResult.SUCCESS
  } ?: false

  /** Loaded when it is first needed, since it slows the app's start. */
  private var context: CastContext? = null
  private var router: MediaRouter? = null
  private var tv: Tv? = readTv()
  private var list: MediaRouteChooserDialog? = null
  private var isAsking = false
  private var isStarted = false

  /** We are going back to a TV, rather than to one that was just chosen. */
  private var isGoingBack = false

  /** The TV's page has said that it shows our cast. */
  private var isConfirmed = false

  /** Since when the lost TV is in sight, by the clock that never jumps. */
  private var inSightSince: Long? = null

  /** What `state` answers. The page asks from another thread. */
  @Volatile private var state = event("off")

  private val permission = activity.activityResultRegistry.register(
    "cast-nearby",
    ActivityResultContracts.RequestPermission(),
  ) { allowed ->
    isAsking = false
    if (allowed) safely { showList() } else tellOnce(event("refused"))
  }

  init {
    if (isAvailable) tv?.let { state = event("lost", it.name) }
  }

  // Called by the page ------------------------------------------------------

  @JavascriptInterface fun available(): Boolean = isAvailable

  @JavascriptInterface fun state(): String = state

  /** Lists the TVs. The first time, Android 17 asks whether the app may see them. */
  @JavascriptInterface
  fun choose() = onUi {
    val isBusy = isAsking || list?.isShowing == true || session()?.let {
      it.isConnecting || it.isConnected
    } == true
    if (!isAvailable || isBusy) return@onUi
    if (Build.VERSION.SDK_INT >= NEARBY_FROM &&
      activity.checkSelfPermission(NEARBY) != PackageManager.PERMISSION_GRANTED
    ) {
      isAsking = true
      permission.launch(NEARBY)
    } else {
      showList()
    }
  }

  @JavascriptInterface
  fun send(text: String) = onUi {
    session()?.takeIf { it.isConnected }?.sendMessage(NAMESPACE, text)
  }

  /** Closes the page on the TV. If it can't, the TV is forgotten all the same. */
  @JavascriptInterface
  fun stop() = onUi {
    val name = tv?.name
    val isReached = session()?.isConnected == true
    forget()
    // The rest is for the page, also if this fails.
    safely { context?.sessionManager?.endCurrentSession(true) }
    // Without a name it was still connecting, so nothing was on the TV.
    if (isReached || name == null) tell(event("off")) else tellOnce(event("unreachable", name))
  }

  // Called by the activity --------------------------------------------------

  fun onStart() = onUi {
    isStarted = true
    lookForTv()
  }

  fun onStop() = onUi {
    isStarted = false
    if (session()?.isConnected == true) saved.edit { putLong("at", System.currentTimeMillis()) }
    stopLooking()
  }

  fun onDestroy() = onUi {
    handler.removeCallbacksAndMessages(null)
    permission.unregister()
    list?.dismiss()
    context?.sessionManager?.removeSessionManagerListener(sessions, CastSession::class.java)
  }

  // Connecting --------------------------------------------------------------

  private fun load(): CastContext =
    context ?: CastContext.getSharedInstance(activity).also {
      it.sessionManager.addSessionManagerListener(sessions, CastSession::class.java)
      context = it
      router = MediaRouter.getInstance(activity)
    }

  private fun session(): CastSession? = context?.sessionManager?.currentCastSession

  private fun showList() {
    val selector = load().mergedSelector ?: return
    // Whatever is chosen now takes the place of the lost one.
    list = MediaRouteChooserDialog(activity).apply {
      routeSelector = selector
      show()
    }
  }

  private val sessions = object : SessionManagerListener<CastSession> {
    override fun onSessionStarting(session: CastSession) = onUi {
      if (isGoingBack) return@onUi
      stopLooking()
      forget()
      tell(event("connecting", nameOf(session)))
    }

    override fun onSessionStarted(session: CastSession, id: String) = onUi {
      if (isGoingBack) {
        askWhose(session)
      } else {
        // Or the app would say for ever that it is connecting.
        safely { isChosen(session) } ?: letGo()
      }
    }

    override fun onSessionStartFailed(session: CastSession, error: Int) = onUi {
      Log.w(TAG, "not connected: $error")
      if (isGoingBack) isLost() else tell(event("off"))
    }

    override fun onSessionSuspended(session: CastSession, reason: Int) = onUi {
      // Google's library tries to go on with the same session, for a while.
      isConfirmed = false
      tv?.let { tell(event("lost", it.name)) }
    }

    override fun onSessionResuming(session: CastSession, id: String) = Unit

    override fun onSessionResumed(session: CastSession, wasSuspended: Boolean) = onUi {
      askWhose(session)
    }

    override fun onSessionResumeFailed(session: CastSession, error: Int) = onUi { isLost() }

    override fun onSessionEnding(session: CastSession) = Unit

    override fun onSessionEnded(session: CastSession, error: Int) = onUi {
      Log.i(TAG, "ended: $error")
      isLost()
    }
  }

  private fun isChosen(session: CastSession) {
    val route = router?.selectedRoute?.id.orEmpty()
    val chosen = Tv(route, nameOf(session), (1_000..9_999).random().toString())
    keep(chosen)
    listen(session)
    tell(event("on", chosen.name, chosen.cast))
  }

  private fun nameOf(session: CastSession): String =
    session.castDevice?.friendlyName ?: router?.selectedRoute?.name.orEmpty()

  /** Not connected any more. Unless that was wanted, the TV is looked for. */
  private fun isLost() {
    isGoingBack = false
    isConfirmed = false
    handler.removeCallbacks(noAnswer)
    val lost = tv
    if (lost == null) {
      if (state != event("off")) tell(event("off"))
      return
    }
    tell(event("lost", lost.name))
    lookForTv()
  }

  // Whose cast the TV shows -------------------------------------------------

  private fun listen(session: CastSession) {
    isConfirmed = false
    session.setMessageReceivedCallbacks(NAMESPACE) { _, _, message ->
      onUi { hear(JSONObject(message)) }
    }
  }

  /** After going back. Until the page has said that the cast is ours, nothing is sent. */
  private fun askWhose(session: CastSession) {
    listen(session)
    session.sendMessage(NAMESPACE, JSONObject().put("ask", "cast").toString())
    handler.removeCallbacks(noAnswer)
    handler.postDelayed(noAnswer, ANSWER_MS)
  }

  /** Going back took too long. It is tried again. */
  private val noAnswer = Runnable {
    safely { if (session() == null) isLost() else context?.sessionManager?.endCurrentSession(false) }
  }

  private fun hear(message: JSONObject) {
    if (!message.has("cast")) return
    val ours = tv ?: return
    val shown = if (message.isNull("cast")) null else message.getString("cast")
    when {
      shown == ours.cast -> {
        handler.removeCallbacks(noAnswer)
        val isBack = isGoingBack || !isOn()
        isGoingBack = false
        isConfirmed = true
        if (isBack) tell(event("on", ours.name, ours.cast))
      }
      // A TV that was just chosen can still show an earlier cast, or none. It shows
      // ours with the first message.
      !isConfirmed && state == event("on", ours.name, ours.cast) -> Unit
      else -> letGo()
    }
  }

  /**
   * Casting is over, and nothing on the TV changes: the last one to cast has it, or
   * connecting failed.
   */
  private fun letGo() {
    forget()
    safely { context?.sessionManager?.endCurrentSession(false) }
    tell(event("off"))
  }

  // Looking for the lost TV -------------------------------------------------

  /** Being there is what makes Android look for TVs. */
  private val routes = object : MediaRouter.Callback() {}

  private val look = object : Runnable {
    override fun run() {
      safely { lookOnce() }
      if (isLooking) handler.postDelayed(this, LOOK_MS)
    }
  }
  private var isLooking = false

  private fun lookForTv() {
    if (!isAvailable || !isStarted || isLooking || tv == null) return
    val selector = load().mergedSelector ?: return
    session()?.let {
      // Android made the activity again, such as for another text size, and the
      // connection outlived it. Nobody else would say so to this new object.
      if (it.isConnected && !isOn()) askWhose(it)
      return
    }
    isLooking = true
    inSightSince = null
    router?.addCallback(selector, routes, MediaRouter.CALLBACK_FLAG_REQUEST_DISCOVERY)
    handler.post(look)
  }

  private fun stopLooking() {
    isLooking = false
    handler.removeCallbacks(look)
    router?.removeCallback(routes)
  }

  private fun lookOnce() {
    val lost = tv ?: return stopLooking()
    val route = router?.routes?.find { it.id == lost.route && it.isEnabled }
    if (route == null) {
      inSightSince = null
      return
    }
    val now = SystemClock.elapsedRealtime()
    val since = inSightSince ?: now.also { inSightSince = it }
    if (now - since < BELIEVE_MS) return
    stopLooking()
    if (route.description == "Poker Tracker ${lost.cast}") {
      isGoingBack = true
      handler.postDelayed(noAnswer, CONNECT_MS)
      // Choosing the one that is still chosen would do nothing.
      if (route.isSelected) router?.unselect(MediaRouter.UNSELECT_REASON_DISCONNECTED)
      route.select()
    } else {
      letGo()
    }
  }

  // What is kept ------------------------------------------------------------

  private fun readTv(): Tv? {
    val route = saved.getString("route", null) ?: return null
    val name = saved.getString("name", null) ?: return null
    val cast = saved.getString("cast", null) ?: return null
    // Its page has closed itself by now.
    val isOver = System.currentTimeMillis() - saved.getLong("at", 0) !in 0..PAGE_LIVES_MS
    if (isOver) {
      saved.edit { clear() }
      return null
    }
    return Tv(route, name, cast)
  }

  private fun keep(chosen: Tv) {
    tv = chosen
    saved.edit {
      putString("route", chosen.route)
      putString("name", chosen.name)
      putString("cast", chosen.cast)
      putLong("at", System.currentTimeMillis())
    }
  }

  private fun forget() {
    tv = null
    isGoingBack = false
    isConfirmed = false
    handler.removeCallbacks(noAnswer)
    stopLooking()
    saved.edit { clear() }
  }

  // Telling the page --------------------------------------------------------

  private fun event(state: String, tv: String? = null, cast: String? = null): String =
    JSONObject().put("state", state).putOpt("tv", tv).putOpt("cast", cast).toString()

  private fun isOn() = tv?.let { state == event("on", it.name, it.cast) } == true

  private fun tell(event: String) {
    state = event
    say(event)
  }

  /** Of something that is over once it is said. */
  private fun tellOnce(event: String) {
    state = event("off")
    say(event)
  }

  private fun say(event: String) {
    webView.evaluateJavascript("window.castChanged?.(${JSONObject.quote(event)})", null)
  }

  /** The page calls from another thread, and Google's library only takes this one. */
  private fun onUi(act: () -> Unit) = activity.runOnUiThread { safely(act) }

  /** A failure of casting never disturbs the app. */
  private fun <T> safely(act: () -> T): T? = try {
    act()
  } catch (error: Exception) {
    Log.w(TAG, error)
    null
  }
}
