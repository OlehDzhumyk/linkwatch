//! A terminal QR code of the sign-in address (`web token --qr`, owner decision 2026-12-08). Crate
//! `qrcodegen` (MIT, no dependencies). Light modules are drawn, dark modules are blank: on the dark
//! background of most terminals the code is dark on light, as a phone camera expects.

use qrcodegen::{QrCode, QrCodeEcc};

/// Light modules around the code. The standard asks for 4; 2 is enough for phone cameras and keeps
/// the code inside a small terminal.
const BORDER: i32 = 2;

/// The code of `text` as lines: half blocks (two modules per character cell) with UTF-8, else
/// two `#` per light module. None when the text does not fit in a QR code.
pub(super) fn render(text: &str, utf8: bool) -> Option<String> {
    let code = QrCode::encode_text(text, QrCodeEcc::Low).ok()?;
    let light = |x: i32, y: i32| {
        let inside = (0..code.size()).contains(&x) && (0..code.size()).contains(&y);
        !inside || !code.get_module(x, y)
    };
    let span = -BORDER..code.size() + BORDER;
    let mut out = String::new();
    if utf8 {
        for y in span.clone().step_by(2) {
            for x in span.clone() {
                // The row below the last one is the terminal background (dark).
                let bottom = y + 1 < span.end && light(x, y + 1);
                out.push(match (light(x, y), bottom) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                });
            }
            out.push('\n');
        }
    } else {
        for y in span.clone() {
            for x in span.clone() {
                out.push_str(if light(x, y) { "##" } else { "  " });
            }
            out.push('\n');
        }
    }
    Some(out)
}

/// The dark modules of the code in `text` (the output of the command), without the border. Tests
/// only: the QR lines are the ones made of code characters alone. Its test needs the test switch
/// of the owner rule, so it exists only with debug assertions (task 0512).
#[cfg(all(test, debug_assertions))]
pub(super) fn parse(text: &str, utf8: bool) -> Option<Vec<Vec<bool>>> {
    let is_code = |l: &&str| {
        l.chars().count() > 20 && if utf8 { l.chars().all(|c| "█▀▄ ".contains(c)) } else { l.chars().all(|c| c == '#' || c == ' ') }
    };
    let lines: Vec<&str> = text.lines().filter(is_code).collect();
    let mut rows: Vec<Vec<bool>> = Vec::new();
    for l in lines {
        if utf8 {
            let (top, bottom) = l.chars().map(|c| (matches!(c, '█' | '▀'), matches!(c, '█' | '▄'))).unzip();
            rows.push(top);
            rows.push(bottom);
        } else {
            let cells: Vec<char> = l.chars().collect();
            rows.push(cells.chunks(2).map(|p| p[0] == '#').collect());
        }
    }
    let width = rows.first()?.len();
    let b = usize::try_from(BORDER).ok()?;
    rows.truncate(width);
    let inner = rows.get(b..width - b)?;
    Some(inner.iter().map(|r| r[b..width - b].iter().map(|light| !light).collect()).collect())
}
