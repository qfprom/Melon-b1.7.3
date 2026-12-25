//! Dates in the world list. Beta leaves their form to Java, which goes by the region the system is set to.

use super::lang::civil;

/// Java 8's short date and time for each region, and for a language alone where the region has no form of its own.
/// All others get the first one. tools/test_date_format_parity.py compares them with Java.
const PATTERNS: &[(&str, &str)] = &[
    ("M/d/yy h:mm a", "en es_US"),
    ("HH:mm dd/MM/yy", "he"),
    ("HH:mm dd/MM/yyyy", "vi"),
    ("MM-dd-yy hh:mm a", "es_HN es_NI es_PR es_SV"),
    ("MM/dd/yy hh:mm a", "es_PA"),
    ("d-M-yy H:mm", "nl"),
    ("d.M.y H:mm", "sl"),
    ("d.M.yy H.mm", "be"),
    ("d.M.yy H:mm", "cs"),
    ("d.M.yy HH:mm", "mk"),
    ("d.M.yy. HH.mm", "sr sr_Latn_BA"),
    ("d.M.yyyy H:mm", "fi sk"),
    ("d.M.yyyy HH:mm", "is"),
    ("d.MM.yy H:mm", "et"),
    ("d/M/yy h:mm a", "en_IN hi_IN"),
    ("d/M/yyyy h:mm a", "el"),
    ("d/M/yyyy, H:mm \u{e19}.", "th"),
    ("d/MM/yy H:mm", "es fr_BE nl_BE"),
    ("d/MM/yy h:mm a", "en_AU en_NZ"),
    ("d/MM/yy hh:mm a", "es_CO es_GT es_MX"),
    ("dd-MM-yy H:mm", "es_CL"),
    ("dd-MM-yy HH:mm", "da"),
    ("dd-MM-yy hh:mm a", "es_BO"),
    ("dd-MM-yyyy H:mm", "pt"),
    ("dd.MM.yy H:mm", "ru uk"),
    ("dd.MM.yy HH:mm", "bg de fr_CH it_CH nb nn no pl_PL"),
    ("dd.MM.yy. HH:mm", "hr_HR"),
    ("dd.MM.yyyy HH:mm", "ro tr"),
    ("dd/MM/yy H.mm", "it"),
    ("dd/MM/yy H:mm", "es_EC id_ID"),
    ("dd/MM/yy HH:mm", "ca en_GB en_IE es_AR fr pt_BR"),
    ("dd/MM/yy a hh:mm", "zh_SG"),
    ("dd/MM/yy h:mm a", "en_CA"),
    ("dd/MM/yy hh:mm a", "ar es_CR es_DO es_PE es_PY es_UY es_VE"),
    ("dd/MM/yyyy HH:mm", "en_MT ga_IE mt"),
    ("dd/MM/yyyy h:mm", "ms_MY"),
    ("dd/MM/yyyy h:mm a", "el_CY"),
    ("yy\u{5e74}M\u{6708}d\u{65e5} ah:mm", "zh_HK"),
    ("yy-M-d ah:mm", "zh"),
    ("yy-MM-dd HH:mm", "fr_CA pl sr_BA"),
    ("yy-MM-dd h.mm.a", "sq"),
    ("yy. M. d a h:mm", "ko"),
    ("yy.M.d HH.mm", "lt"),
    ("yy.d.M HH:mm", "lv"),
    ("yy/MM/dd H:mm", "ja"),
    ("yy/MM/dd HH:mm", "ga id ms"),
    ("yyyy-MM-dd HH:mm", "sv"),
    ("yyyy.MM.dd HH:mm", "hr"),
    ("yyyy.MM.dd. H:mm", "hu"),
    ("yyyy/M/d a h:mm", "zh_TW"),
    ("yyyy/MM/dd h:mm a", "en_ZA"),
];

/// Morning and afternoon where they are not AM and PM.
const HALVES: &[(&str, &str)] = &[
    ("a.m. p.m.", "es_US"),
    ("PD MD", "sq"),
    ("\u{3c0}\u{3bc} \u{3bc}\u{3bc}", "el"),
    ("\u{3a0}\u{39c} \u{39c}\u{39c}", "el_CY"),
    ("\u{635} \u{645}", "ar"),
    ("\u{92a}\u{942}\u{930}\u{94d}\u{935}\u{93e}\u{939}\u{94d}\u{928} \u{905}\u{92a}\u{930}\u{93e}\u{939}\u{94d}\u{928}", "hi_IN"),
    ("\u{4e0a}\u{5348} \u{4e0b}\u{5348}", "zh"),
    ("\u{c624}\u{c804} \u{c624}\u{d6c4}", "ko"),
];

/// The entry for a region such as `sr_Latn_BA`, else for the same without its script, else for the language.
fn find(table: &[(&'static str, &str)], region: &str) -> Option<&'static str> {
    let (language, place) = (region.split('_').next()?, region.rsplit('_').next()?);
    [region, &format!("{language}_{place}"), language]
        .iter()
        .find_map(|name| table.iter().find(|(_, names)| names.split(' ').any(|n| n == *name)))
        .map(|(entry, _)| *entry)
}

/// A local time in milliseconds in the short form of a region, such as `en_US`.
pub fn short_date(ms: i64, region: &str) -> String {
    let (year, month, day, hour, minute) = civil(ms);
    // Thailand counts the years from the Buddha.
    let year = if region == "th_TH" { year + 543 } else { year };
    let pattern = find(PATTERNS, region).unwrap_or(PATTERNS[0].0);
    let halves = find(HALVES, region).unwrap_or("AM PM");
    let (mut out, mut rest) = (String::new(), pattern);
    while let Some(letter) = rest.chars().next() {
        let len = rest.chars().take_while(|c| *c == letter).count();
        let value = match letter {
            'y' if len == 2 => year.rem_euclid(100),
            'y' => year,
            'M' => month,
            'd' => day,
            'H' => hour,
            'h' if hour % 12 == 0 => 12,
            'h' => hour % 12,
            'm' => minute,
            _ => {
                match halves.split_once(' ') {
                    Some((am, pm)) if letter == 'a' => out += if hour < 12 { am } else { pm },
                    _ => out.push(letter),
                }
                rest = &rest[letter.len_utf8()..];
                continue;
            }
        };
        out += &format!("{value:0len$}");
        rest = &rest[len..];
    }
    if region == "hi_IN" {
        // The only region whose numbers Java writes in other digits.
        out = out.chars().map(|c| c.to_digit(10).and_then(|d| char::from_u32(0x966 + d)).unwrap_or(c)).collect();
    }
    out
}

/// The region that the system writes dates for, such as `en_US`.
#[cfg(windows)]
pub fn system_region() -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, size: i32) -> i32;
    }
    // LOCALE_NAME_MAX_LENGTH
    let mut name = [0u16; 85];
    // SAFETY: the buffer has the size that is given. The count that comes back includes the zero at the end.
    let len = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..(len.max(1) - 1) as usize]).replace('-', "_")
}

/// The region that the system writes dates for, such as `en_US`.
#[cfg(not(windows))]
pub fn system_region() -> String {
    let set = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()));
    set.unwrap_or_default().split(['.', '@']).next().unwrap_or_default().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_follow_the_region() {
        // Half past midnight on 5 March 2009.
        let at = 1_236_213_000_000;
        for (region, shown) in [
            ("en_US", "3/5/09 12:30 AM"),
            ("", "3/5/09 12:30 AM"),
            ("en_DE", "3/5/09 12:30 AM"),
            ("de_DE", "05.03.09 00:30"),
            ("nb_NO", "05.03.09 00:30"),
            ("en_GB", "05/03/09 00:30"),
            ("sr_Latn_RS", "5.3.09. 00.30"),
            ("sl_SI", "5.3.2009 0:30"),
            ("th_TH", "5/3/2552, 0:30 \u{e19}."),
            ("zh_Hans_CN", "09-3-5 \u{4e0a}\u{5348}12:30"),
        ] {
            assert_eq!(short_date(at, region), shown, "{region}");
        }
    }
}
