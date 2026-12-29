#[derive(Clone, Debug, Default)]
pub struct PrayerTimes {
    pub date: String,
    pub fajr: String,
    pub dohr: String,
    pub asr: String,
    pub maghreb: String,
    pub isha: String,
}

impl PrayerTimes {
    pub fn get(&self, prayer: &str) -> &str {
        match prayer {
            "Fajr" => &self.fajr,
            "Dohr" => &self.dohr,
            "Asr" => &self.asr,
            "Maghreb" => &self.maghreb,
            "Isha" => &self.isha,
            _ => "",
        }
    }

    pub fn time_string(&self, prayer: &str) -> String {
        let v = self.get(prayer);
        if v.is_empty() {
            "--:--".to_string()
        } else {
            v.to_string()
        }
    }

    /// Minutes since midnight, or None if the time string cannot be parsed.
    pub fn minutes(&self, prayer: &str) -> Option<i32> {
        parse_hhmm(self.get(prayer))
    }
}

pub fn parse_hhmm(time_str: &str) -> Option<i32> {
    let mut parts = time_str.split(':');
    let h: i32 = parts.next()?.trim().parse().ok()?;
    let m: i32 = parts.next()?.trim().parse().ok()?;
    if (0..24).contains(&h) && (0..60).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}
