//! The guest copies of the answers that show places (task 0840): the site plan, the measurement plan
//! and the control card. Every field is named, with no `..` (see the module text of `guest_view`).

use super::control::ControlResponse;
use super::guest_names::GuestNames;
use super::site::{PlanItem, PlanResponse};
use crate::site::{AreaView, BuildingView, FloorView, PointView, RfPathEstimate, UnitView, VerticalNeighbor};

/// The site plan: a building loses its street address, a point its MAC, its BSSIDs and its notes
/// (task 0540 f2), a door its label. Each id and name is the neutral one (task 0840). The geometry,
/// the floor numbers and the kinds stay: the map needs them.
pub(crate) fn strip_site<'a>(buildings: &mut [BuildingView<'a>], names: &'a GuestNames) {
    for b in buildings {
        let BuildingView { id, name, address, floors } = b;
        (*name, *address) = (names.place_name(id), None);
        *id = names.place(id);
        for FloorView { floor: _, width_m: _, depth_m: _, units } in floors {
            units.iter_mut().for_each(|u| strip_unit(u, names));
        }
    }
}

fn strip_unit<'a>(u: &mut UnitView<'a>, names: &'a GuestNames) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let UnitView {
        id, full_id, label, type_id, x: _, y: _, width_m: _, depth_m: _, rooms, fixed, walls: _, doors, points
    } = u;
    let shown = names.place_name(full_id);
    (*id, *label, *type_id, *doors) = (shown, shown, names.type_name(type_id), names.doors(full_id));
    *full_id = names.place(full_id).into();
    for a in rooms {
        let place = a.full_id.map_or("", |f| names.place_name(f));
        strip_area(a, place, names);
    }
    for a in fixed {
        let area = names.area_name(a.name);
        strip_area(a, area, names);
    }
    for PointView { id, full_id, name, kind: _, at: _, mac, bssids, notes } in points {
        let shown = names.place_name(full_id);
        (*id, *name, *full_id) = (shown, shown, names.place(full_id));
        (*mac, *bssids, *notes) = (None, &[], None);
    }
}

/// `shown`: the neutral name of the room or of the fixed area.
fn strip_area<'a>(a: &mut AreaView<'a>, shown: &'a str, names: &'a GuestNames) {
    let AreaView { id, full_id, name, poly: _, centroid: _, above, below, rf } = a;
    *name = shown;
    id.iter_mut().for_each(|i| *i = shown);
    full_id.iter_mut().for_each(|f| *f = names.place(f));
    for VerticalNeighbor { point, name, unit, unit_label, floor: _, kind: _ } in above.iter_mut().chain(below) {
        *name = names.place_name(point).into();
        *point = names.place(point).into();
        *unit_label = names.place_name(unit).into();
        *unit = names.place(unit).into();
    }
    rf.iter_mut().for_each(|r| strip_rf(r, names));
}

/// The router that an estimate is made to. The distance and the walls stay.
pub(super) fn strip_rf(r: &mut RfPathEstimate, names: &GuestNames) {
    let RfPathEstimate { router_point, distance_m: _, walls_crossed: _, floors_crossed: _, obstacle_loss_db: _ } = r;
    *router_point = names.place(router_point).into();
}

/// The measurement plan: neutral places, no note of the plan entry. The numbers stay.
pub(crate) fn strip_plan(p: &mut PlanResponse, names: &GuestNames) {
    let PlanResponse { site: _, current_point, min_session_s: _, items } = p;
    current_point.iter_mut().for_each(|c| *c = names.place(c).into());
    for i in items {
        #[rustfmt::skip] // One line per few fields: the size rule counts lines.
        let PlanItem {
            point, planned: _, name, building, building_name, unit, unit_label, floor: _, note, target_s: _, measured_s: _, sessions: _,
            status: _, availability_pct: _, drops_per_h: _, last_session
        } = i;
        let full_unit = building.as_deref().zip(unit.as_deref()).map(|(b, u)| format!("{b}/{u}"));
        *unit = full_unit.map(|u| names.place_name(&u).to_string());
        *building = building.as_deref().map(|b| names.place(b).to_string());
        (*building_name, *unit_label) = (building.clone(), unit.clone());
        *name = names.place_name(point).into();
        *point = names.place(point).into();
        *note = None;
        last_session.iter_mut().for_each(|s| *s = names.session_id(s));
    }
}

/// The control card: the neutral points, no label and no note (review 0491 r1 f2). A guest cannot
/// switch sessions, so the points are for reading only.
pub(crate) fn strip_control(c: &mut ControlResponse, names: &GuestNames) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let ControlResponse {
        enabled: _, reason: _, off: _, point, label, note, session, started: _, site: _, known_points, min_interval_s: _, access: _, undo: _
    } = c;
    (*label, *note) = (None, None);
    point.iter_mut().chain(known_points).for_each(|p| *p = names.place(p).into());
    session.iter_mut().for_each(|s| *s = names.session_id(s));
}
