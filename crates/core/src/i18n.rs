//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// Which language the interface is shown in. English needs no table; the others
/// are `pl.txt` and `pt.txt`, one `English = translation` line per key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiLang {
    #[default]
    En,
    Pl,
    PtBr,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: UiLang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}
pub fn language() -> UiLang {
    match LANG.load(Ordering::Relaxed) {
        1 => UiLang::Pl,
        2 => UiLang::PtBr,
        _ => UiLang::En,
    }
}
/// Kept for callers that only distinguish Polish from the rest.
pub fn set_polish(on: bool) {
    set(if on { UiLang::Pl } else { UiLang::En });
}
pub fn polish() -> bool {
    language() == UiLang::Pl
}
pub fn portuguese() -> bool {
    language() == UiLang::PtBr
}
/// Polish and Portuguese write decimals with a comma.
pub fn comma_decimal() -> bool {
    language() != UiLang::En
}

fn pl_table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("pl.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}
fn pt_table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("pt.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    match language() {
        UiLang::Pl => pl_table().get(en).copied().unwrap_or(en),
        UiLang::PtBr => pt_table().get(en).copied().unwrap_or(en),
        UiLang::En => en,
    }
}
/// Whether every translation table has this key.
pub fn known(en: &str) -> bool {
    pl_table().contains_key(en) && pt_table().contains_key(en)
}

/// `n` of something, with each language's plural forms:
/// `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"], ["app", "apps"])`.
/// Portuguese distinguishes only one and many, like English, but with its own words
/// (`"item"`/`"itens"` cannot be derived from the English pair).
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3], pt: [&str; 2]) -> String {
    let word = match language() {
        UiLang::Pl => match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        },
        UiLang::PtBr => {
            if n == 1 {
                pt[0]
            } else {
                pt[1]
            }
        }
        UiLang::En => {
            if n == 1 {
                one
            } else {
                many
            }
        }
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const MONTHS_PT: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
const MONTHS_PT_NOM: [&str; 12] = ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const DAYS_PT: [&str; 7] = ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const SHORT_PT: [&str; 7] = ["seg.", "ter.", "qua.", "qui.", "sex.", "sáb.", "dom."];

pub fn weekday(w: usize) -> &'static str {
    match language() {
        UiLang::Pl => DAYS_PL[w % 7],
        UiLang::PtBr => DAYS_PT[w % 7],
        UiLang::En => DAYS[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match language() {
        UiLang::Pl => SHORT_PL[w % 7],
        UiLang::PtBr => SHORT_PT[w % 7],
        UiLang::En => &DAYS[w % 7][..3],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match language() {
        UiLang::Pl => MONTHS_PL_NOM[i],
        UiLang::PtBr => MONTHS_PT_NOM[i],
        UiLang::En => MONTHS[i],
    }
}
/// Polish and Portuguese names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `quinta-feira, 24 de dezembro`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match language() {
        UiLang::Pl => format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i]),
        UiLang::PtBr => format!("{}, {} de {}", weekday(d.weekday()), d.d, MONTHS_PT[i]),
        UiLang::En => format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let pt = ["arquivo", "arquivos"];
        let f = |n| plural(n, "file", "files", p, pt);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set(UiLang::Pl);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set(UiLang::PtBr);
        assert!(portuguese() && comma_decimal() && !polish());
        assert_eq!((f(1), f(2)), ("1 arquivo".into(), "2 arquivos".into()));
        assert_eq!((0..7).map(weekday_short).collect::<Vec<_>>(), ["seg.", "ter.", "qua.", "qui.", "sex.", "sáb.", "dom."]);
        assert_eq!(month(12), "Dezembro");
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "quinta-feira, 24 de dezembro");
        assert_eq!(tr("Close"), "Fechar");
        set(UiLang::En);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }

    #[test]
    fn every_polish_key_has_a_portuguese_one() {
        assert!(pl_table().keys().all(|k| known(k)), "pt.txt is missing keys from pl.txt");
        assert!(pt_table().keys().all(|k| known(k)), "pl.txt is missing keys from pt.txt");
    }
}
