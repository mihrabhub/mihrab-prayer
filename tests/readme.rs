//! The README's Rust example, verbatim between the marks (`bindings/python/tests/test_readme.py` compares them).

#[test]
fn readme_example() -> Result<(), Box<dyn std::error::Error>> {
    // README-BEGIN
    use mihrab_prayer::{Asr, CountryRules, Location, Method, MethodPreset, PerPrayer, PrayerEngine, Rules, Settings};

    let casablanca = Location::new(33.5731, -7.5898, "Africa/Casablanca").with_country("MA");
    let paris = Location::new(48.8566, 2.3522, "Europe/Paris").with_country("FR");

    // Calibrated countries by their official rule, the Muslim World League's method elsewhere
    let engine = PrayerEngine::default();
    let calc = engine.prepare(&casablanca)?;                 // prepare once, compute many days
    let day = calc.day_str("2026-12-13")?;
    println!("fajr {}  maghrib {}", day.fajr.time24, day.maghrib.time24);

    // What you set is applied everywhere, official rules included; the rest comes from the method
    let rules = Rules::using([Method::Calibrated, Method::LocalAuthority, MethodPreset::Mwl.into()])
        .with(Settings::new().asr(Asr::Hanafi).offsets(PerPrayer::default().fajr(2.0)))
        .country(CountryRules::new("FR").using([MethodPreset::France.into()]));
    println!("{:?}", rules.resolve(&paris)?);                // the rule in effect there

    let year = engine.prepare((&paris, &rules))?.year(2026)?;  // rules for one place
    engine.set_rules(rules);                                 // or for all: safe while other threads compute
    // README-END
    assert!(!engine.is_current(&calc) && year.len() == 365 && day.fajr.minutes.is_some());
    Ok(())
}
