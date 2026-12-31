# The page calls these by name.
-keepclassmembers class io.pokertracker.mobile.** {
  @android.webkit.JavascriptInterface <methods>;
}

# Google's library makes it by the name in the manifest.
-keep class io.pokertracker.mobile.CastSetup { <init>(); }
