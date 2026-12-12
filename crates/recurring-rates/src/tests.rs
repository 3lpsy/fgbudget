use super::{Averages, Rate, Sum};

#[test]
fn annual_and_weekly_costs_use_the_same_year() {
    let annual = Rate::new(-12000, -12000, 1, 1).unwrap();
    let weekly = Rate::new(-1200, -1200, 52, 1).unwrap();
    assert_eq!(annual.averages().unwrap().monthly, -1000);
    assert_eq!(weekly.averages().unwrap().yearly, -62400);
    let mut combined = Sum::default();
    combined.add(annual);
    combined.add(weekly);
    assert_eq!(
        combined.averages(),
        Some(Averages {
            weekly: -1431,
            monthly: -6200,
            yearly: -74400
        })
    );
}

#[test]
fn round_only_after_the_range_interval_and_period() {
    let tiny = Rate::new(1, 2, 12, 5).unwrap();
    let mut combined = Sum::default();
    for _ in 0..10 {
        combined.add(tiny);
    }
    assert_eq!(combined.averages().unwrap().monthly, 3);
    assert_eq!(combined.averages().unwrap().yearly, 36);
    assert!(Rate::new(-10, 10, 52, 1).is_none());
}
