use poker_core::*;

#[test]
fn parses_both_number_styles() {
    for (text, cents) in [
        ("10000", 1_000_000),
        ("10.000", 1_000_000),
        ("10,000", 1_000_000),
        ("1.234,50", 123_450),
        ("1,234.50", 123_450),
        ("10,5", 1_050),
        (" 1.000.000 ", 100_000_000),
    ] {
        assert_eq!(parse_money(text), Ok(cents), "{text}");
    }
    for text in [
        "",
        "-5",
        "10.0000",
        "1.00.000",
        "abc",
        "99999999999999999999",
    ] {
        assert!(parse_money(text).is_err(), "{text}");
    }
}

#[test]
fn formats_signs() {
    assert_eq!(format_money(1_000_000, "$"), "$10,000");
    assert_eq!(format_money(1_050, "$"), "$10.50");
    assert_eq!(format_signed(-2_000_000, "$"), "−$20,000");
    assert_eq!(format_signed(0, "$"), "$0");
}

#[test]
fn parses_zero_and_the_largest_amount() {
    assert_eq!(parse_money("0"), Ok(0));
    assert_eq!(parse_money("0,00"), Ok(0));
    assert_eq!(parse_money("0.05"), Ok(5));
    assert_eq!(parse_money("10000,50"), Ok(1_000_050));
    assert_eq!(parse_money("92233720368547758.07"), Ok(i64::MAX));
}

#[test]
fn rejects_malformed_amounts() {
    for text in [
        "   ",
        "1.234.50", // same character for grouping and decimals
        "1,234,5",
        "1234.567",  // first group has 1 to 3 digits
        "1.234,567", // mixed grouping characters
        "1.234,567.000",
        ".5",
        "5.",
        "1..000",
        ".000",
        "10 000",
        "+5",
        "$5",
        "5$",
        "−5",
        "1e3",
        "١٠",
        "92233720368547758.08", // one cent too many
        "92233720368547759",    // overflows when turned into cents
    ] {
        assert_eq!(parse_money(text), Err(RuleError::BadAmount), "{text:?}");
    }
}

#[test]
fn formats_cents_grouping_and_extremes() {
    assert_eq!(format_money(0, "$"), "$0");
    assert_eq!(format_money(5, "$"), "$0.05");
    assert_eq!(format_money(100_000_000, "COP"), "COP1,000,000");
    assert_eq!(format_money(-1_050, "$"), "−$10.50");
    assert_eq!(format_signed(200_000, "$"), "+$2,000");
    assert_eq!(format_signed(i64::MAX, "$"), "+$92,233,720,368,547,758.07");
    assert_eq!(format_money(i64::MIN, "$"), "−$92,233,720,368,547,758.08");
    assert_eq!(format_signed(i64::MIN, "$"), "−$92,233,720,368,547,758.08");
}

/// `0.500` could mean half a unit or five hundred, so it is refused.
#[test]
fn rejects_grouped_amounts_starting_with_zero() {
    for text in [
        "0.500",
        "0,125",
        "000.000",
        "01.000",
        "0.000,50",
        "00,500.00",
    ] {
        assert_eq!(parse_money(text), Err(RuleError::BadAmount), "{text}");
    }
    for (text, cents) in [("0", 0), ("0.50", 50), ("0,5", 50)] {
        assert_eq!(parse_money(text), Ok(cents), "{text}");
    }
}
