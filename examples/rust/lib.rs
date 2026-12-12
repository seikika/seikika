pub fn price(units: u32) -> u32 {
    units * 12
}

#[test]
fn two_units() {
    assert_eq!(price(2), 24);
}
