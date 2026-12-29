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

#[test]
fn quick_amounts_are_half_one_and_two_times_the_usual_one() {
    let chips = Settings::default().chip_set;
    assert_eq!(
        quick_amounts(&chips, 1_000_000),
        [500_000, 1_000_000, 2_000_000]
    );
}

#[test]
fn quick_amounts_leave_out_what_cannot_be_paid() {
    let chips = Settings::default().chip_set;
    // Half of $300 is not a multiple of $100.
    assert_eq!(quick_amounts(&chips, 30_000), [30_000, 60_000]);
    let cent = [ChipKind {
        name: "White".to_string(),
        color: "#d9d9d9".to_string(),
        value: 1,
    }];
    // Half of 3 cents is not a whole number of cents.
    assert_eq!(quick_amounts(&cent, 3), [3, 6]);
    assert_eq!(
        quick_amounts(&cent, MAX_BUY_IN),
        [MAX_BUY_IN / 2, MAX_BUY_IN]
    );
}

#[test]
fn counts_are_whole_numbers_and_blank_is_none() {
    for (typed, count) in [
        ("", 0),
        (" ", 0),
        ("0", 0),
        (" 12 ", 12),
        ("100000", 100_000),
    ] {
        assert_eq!(parse_count(typed), Ok(count), "{typed:?}");
    }
    for typed in [
        "100001",
        "99999999999",
        "1.5",
        "1,000",
        "-1",
        "+1",
        "1 2",
        "ten",
    ] {
        assert_eq!(parse_count(typed), Err(RuleError::BadCount), "{typed:?}");
    }
}

#[test]
fn whole_numbers_have_no_separators() {
    assert_eq!(parse_whole(" 5000 "), Some(5_000));
    assert_eq!(parse_whole("0"), Some(0));
    assert_eq!(parse_whole("4294967295"), Some(u32::MAX));
    for typed in ["", " ", "4294967296", "1,000", "1.5", "-1", "+1", "ten"] {
        assert_eq!(parse_whole(typed), None, "{typed:?}");
    }
}

#[test]
fn throwaway_that_fails() {
    assert_eq!(1, 2);
}
