//! The measured-points table and the incident table, in Markdown and HTML.

use super::{cause_label, html_esc, md_cell};
use crate::{SupportIncidentRow, SupportLang, SupportPack, SupportPointRow, i18n};
use lw_core::analyze::coverage_msg;
use lw_core::pack_rules::RowOrder;
use lw_core::verdict::printed_point_dbm;
use std::fmt::Write;

fn dash() -> String {
    "-".into()
}

/// The cells of a point row after the label and the path, not escaped.
struct PointCells {
    hours: String,
    availability: String,
    outages_per_h: String,
    gw: String,
    net: String,
    wifi: String,
    rf: String,
}

fn point_cells(p: &SupportPointRow, lang: SupportLang) -> PointCells {
    let u = i18n::units(lang);
    let ms = u.ms;
    let net = match (p.net_rtt_med, p.loaded_net_rtt_med) {
        (Some(a), Some(b)) => format!("{a:.1} / {b:.1} {ms}"),
        (Some(a), None) => format!("{a:.1} {ms}"),
        _ => dash(),
    };
    let wifi = match (p.signal_med, p.retry_rate_per_min) {
        (Some(sig), Some(ret)) => format!("{} dBm ({ret:.0}{})", printed_point_dbm(sig), u.per_min),
        (Some(sig), None) => format!("{} dBm", printed_point_dbm(sig)),
        _ => dash(),
    };
    let rf = match (p.distance_m, p.walls_crossed, p.obstacle_loss_db) {
        (Some(d), Some(w), Some(db)) => format!("{d:.1} {}, {w}{} (-{db:.0} dB)", u.metre, u.walls),
        _ => dash(),
    };
    let none = || i18n::no_data(lang).to_string();
    PointCells {
        hours: p.hours.map_or_else(none, |v| format!("{v:.1}")),
        availability: p.availability_pct.map_or_else(none, |v| format!("{v:.2}%")),
        outages_per_h: p.outages_per_h.map_or_else(none, |v| format!("{v:.2}")),
        gw: p.gw_rtt_med.map_or_else(dash, |v| format!("{v:.1} {ms}")),
        net,
        wifi,
        rf,
    }
}

pub(super) fn md_points(s: &mut String, pack: &SupportPack) {
    let h = i18n::sec_headings(pack.lang);
    let _ = writeln!(s, "\n## {}\n", h.points);
    let _ = writeln!(s, "| {} |", h.point_cols.join(" | "));
    let _ = writeln!(s, "|{}", "---|".repeat(h.point_cols.len()));
    for p in &pack.points {
        let c = point_cells(p, pack.lang);
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            md_cell(&p.label),
            md_cell(&p.iface),
            c.hours,
            c.availability,
            c.outages_per_h,
            c.gw,
            c.net,
            c.wifi,
            c.rf,
            md_cell(&p.status),
        );
    }
    let notes = coverage_notes(pack);
    if !notes.is_empty() {
        s.push('\n');
        for n in notes {
            let _ = writeln!(s, "- {}", md_cell(&n));
        }
    }
}

/// The coverage sentence of each point row that has one (task 0470), after its label: the
/// availability of such a row counts only its measured time.
fn coverage_notes(pack: &SupportPack) -> Vec<String> {
    let line = |p: &SupportPointRow| p.coverage.map(|c| format!("{}: {}", p.label, i18n::message(pack.lang, &coverage_msg(&p.iface, &c))));
    pack.points.iter().filter_map(line).collect()
}

fn html_head(s: &mut String, cols: &[&str]) {
    s.push_str("<table><thead><tr>");
    for col in cols {
        let _ = write!(s, "<th>{}</th>", html_esc(col));
    }
    s.push_str("</tr></thead><tbody>\n");
}

pub(super) fn html_points(s: &mut String, pack: &SupportPack) {
    let h = i18n::sec_headings(pack.lang);
    let _ = writeln!(s, "<h2>{}</h2>", html_esc(h.points));
    let mut cols = h.point_cols;
    cols[6] = h.net_rtt_short;
    html_head(s, &cols);
    for p in &pack.points {
        let c = point_cells(p, pack.lang);
        let _ = writeln!(
            s,
            "<tr><td>{}</td><td class=\"mono\">{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            html_esc(&p.label),
            html_esc(&p.iface),
            html_esc(&c.hours),
            html_esc(&c.availability),
            html_esc(&c.outages_per_h),
            html_esc(&c.gw),
            html_esc(&c.net),
            html_esc(&c.wifi),
            html_esc(&c.rf),
            html_esc(&p.status),
        );
    }
    s.push_str("</tbody></table>\n");
    for n in coverage_notes(pack) {
        let _ = writeln!(s, "<p>{}</p>", html_esc(&n));
    }
}

/// The state and cause cells in the pack language.
fn state_and_cause(inc: &SupportIncidentRow, lang: SupportLang) -> (String, String) {
    (i18n::state_name(lang, &inc.state).to_string(), cause_label(inc, lang))
}

pub(super) fn md_incidents(s: &mut String, pack: &SupportPack) {
    let h = i18n::sec_headings(pack.lang);
    let _ = writeln!(s, "\n## {}\n", h.incidents);
    if pack.incidents.is_empty() {
        let _ = writeln!(s, "_{}_\n", h.no_incidents);
        return;
    }
    let _ = writeln!(s, "{}\n", i18n::incidents_shown(pack.lang, RowOrder::of(pack.audience), pack.incidents.len(), pack.incidents_total));
    let _ = writeln!(s, "| {} |", h.incident_cols.join(" | "));
    let _ = writeln!(s, "|{}", "---|".repeat(h.incident_cols.len()));
    for inc in &pack.incidents {
        let (state, cause) = state_and_cause(inc, pack.lang);
        let _ = writeln!(
            s,
            "| {} | {} | {:.0} | {} | {} | {} | {} |",
            md_cell(&inc.start_utc),
            md_cell(&inc.start_local),
            inc.duration_s,
            md_cell(&inc.iface),
            md_cell(&state),
            md_cell(&cause),
            md_cell(&inc.detail),
        );
    }
}

pub(super) fn html_incidents(s: &mut String, pack: &SupportPack) {
    let h = i18n::sec_headings(pack.lang);
    let _ = writeln!(s, "<h2>{}</h2>", html_esc(h.incidents));
    if pack.incidents.is_empty() {
        let _ = writeln!(s, "<p>{}</p>", html_esc(h.no_incidents));
        return;
    }
    let shown = i18n::incidents_shown(pack.lang, RowOrder::of(pack.audience), pack.incidents.len(), pack.incidents_total);
    let _ = writeln!(s, "<p>{}</p>", html_esc(&shown));
    html_head(s, &h.incident_cols);
    for inc in &pack.incidents {
        let (state, cause) = state_and_cause(inc, pack.lang);
        let _ = writeln!(
            s,
            "<tr><td class=\"mono\">{}</td><td class=\"mono\">{}</td><td>{:.0}</td><td class=\"mono\">{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            html_esc(&inc.start_utc),
            html_esc(&inc.start_local),
            inc.duration_s,
            html_esc(&inc.iface),
            html_esc(&state),
            html_esc(&cause),
            html_esc(&inc.detail),
        );
    }
    s.push_str("</tbody></table>\n");
}
