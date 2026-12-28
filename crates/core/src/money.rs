use crate::{
    Cents, ChipKind, MAX_BUY_IN, MAX_CHIP_COUNT, MAX_CHIP_KINDS, MAX_CHIP_VALUE, MAX_NAME_CHARS,
    RuleError,
};

const SEPARATORS: [char; 2] = ['.', ','];

/// Parses a typed amount such as `10000`, `10.000` or `1,234.50`. The last
/// separator marks decimals only when one or two digits follow it; otherwise
/// separators group thousands, and the first group cannot start with `0`.
pub fn parse_money(text: &str) -> Result<Cents, RuleError> {
    parse_cents(text.trim()).ok_or(RuleError::BadAmount)
}

fn parse_cents(text: &str) -> Option<Cents> {
    let (whole, decimal) = match text.rfind(SEPARATORS) {
        Some(at) if matches!(text.len() - at - 1, 1 | 2) => {
            let separator = text[at..].chars().next();
            (&text[..at], separator.map(|c| (c, &text[at + 1..])))
        }
        _ => (text, None),
    };

    let grouping = whole.chars().find(|c| SEPARATORS.contains(c));
    let digits = match grouping {
        None => whole.to_string(),
        Some(grouping) => {
            if decimal.is_some_and(|(separator, _)| separator == grouping) {
                return None;
            }
            let mut groups = whole.split(grouping);
            let first = groups.next()?;
            // A leading zero, as in `0.500`, suggests decimals were meant.
            if !(1..=3).contains(&first.len())
                || first.starts_with('0')
                || !groups.all(|group| group.len() == 3)
            {
                return None;
            }
            whole.replace(grouping, "")
        }
    };

    let cents = number(&digits)?.checked_mul(100)?;
    match decimal {
        None => Some(cents),
        Some((_, fraction)) => {
            let scale = if fraction.len() == 1 { 10 } else { 1 };
            cents.checked_add(number(fraction)? * scale)
        }
    }
}

/// A non-empty run of ASCII digits that fits in an `i64`.
fn number(digits: &str) -> Option<i64> {
    // `parse` alone would accept a sign.
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Parses a typed number of chips of one color. Blank means none.
pub fn parse_count(text: &str) -> Result<u32, RuleError> {
    if text.trim().is_empty() {
        return Ok(0);
    }
    parse_whole(text)
        .filter(|&count| count <= MAX_CHIP_COUNT)
        .ok_or(RuleError::BadCount)
}

/// Parses a typed whole number, such as a blind. There are no separators, which
/// could be read as decimals.
pub fn parse_whole(text: &str) -> Option<u32> {
    u32::try_from(number(text.trim())?).ok()
}

/// Formats an amount as `$10,000` or `$10.50`, with `−` before negative ones.
pub fn format_money(cents: Cents, symbol: &str) -> String {
    let sign = if cents < 0 { "−" } else { "" };
    let absolute = cents.unsigned_abs();

    let units = (absolute / 100).to_string();
    let mut grouped = String::new();
    for (i, digit) in units.chars().enumerate() {
        if i > 0 && (units.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }

    match absolute % 100 {
        0 => format!("{sign}{symbol}{grouped}"),
        fraction => format!("{sign}{symbol}{grouped}.{fraction:02}"),
    }
}

/// Like [`format_money`], with `+` before positive amounts.
pub fn format_signed(cents: Cents, symbol: &str) -> String {
    let sign = if cents > 0 { "+" } else { "" };
    format!("{sign}{}", format_money(cents, symbol))
}

/// Checks a chip set: how many chips, their names, colors and values, and that
/// every value is a multiple of the smallest.
pub fn check_chip_set(chips: &[ChipKind]) -> Result<(), RuleError> {
    if chips.len() > MAX_CHIP_KINDS || !chips.iter().all(is_valid_chip) {
        return Err(RuleError::BadChipSet);
    }
    let smallest = smallest_chip(chips).ok_or(RuleError::BadChipSet)?;
    if chips.iter().any(|chip| chip.value % smallest != 0) {
        return Err(RuleError::ChipValuesNotMultiples);
    }
    Ok(())
}

/// A chip set as it is stored: checked, with the names trimmed.
pub(crate) fn take_chip_set(mut chips: Vec<ChipKind>) -> Result<Vec<ChipKind>, RuleError> {
    check_chip_set(&chips)?;
    for chip in &mut chips {
        chip.name = chip.name.trim().to_string();
    }
    Ok(chips)
}

/// Checks an amount put in, or the usual one: within limits and a multiple of
/// the smallest chip.
pub fn check_buy_in(chips: &[ChipKind], amount: Cents) -> Result<(), RuleError> {
    if !(1..=MAX_BUY_IN).contains(&amount) {
        return Err(RuleError::BadAmount);
    }
    if smallest_chip(chips).is_none_or(|value| amount % value != 0) {
        return Err(RuleError::NotAChipMultiple);
    }
    Ok(())
}

/// The value every buy-in is a multiple of.
pub fn smallest_chip(chips: &[ChipKind]) -> Option<Cents> {
    chips.iter().map(|chip| chip.value).min()
}

/// Amounts to offer for a buy-in: half, one and two times the usual one,
/// without those that can't be paid out in `chips`.
pub fn quick_amounts(chips: &[ChipKind], usual: Cents) -> Vec<Cents> {
    let half = (usual % 2 == 0).then_some(usual / 2);
    [half, Some(usual), usual.checked_mul(2)]
        .into_iter()
        .flatten()
        .filter(|&amount| check_buy_in(chips, amount).is_ok())
        .collect()
}

fn is_valid_chip(chip: &ChipKind) -> bool {
    let name = chip.name.trim().chars().count();
    let color = chip
        .color
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
    (1..=MAX_NAME_CHARS).contains(&name) && color && (1..=MAX_CHIP_VALUE).contains(&chip.value)
}
