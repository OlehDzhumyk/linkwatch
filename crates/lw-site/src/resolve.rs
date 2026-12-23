//! From the parsed site file to the resolved [`Site`]: validation of unit types, placement of
//! units, points in site coordinates and the measurement plan.

use super::*;

/// Validated geometry of a unit type, in unit coordinates.
struct TypeGeom<'a> {
    t: &'a UnitType,
    rooms: Vec<(String, String, Vec<[f64; 2]>)>,
    fixed: Vec<(String, Vec<[f64; 2]>)>,
}

fn validate_segment(what: &str, from: [f64; 2], to: [f64; 2], w: f64, d: f64) -> anyhow::Result<()> {
    finite(what, &from)?;
    finite(what, &to)?;
    anyhow::ensure!(inside(from, w, d) && inside(to, w, d), "{what}: segment {from:?}..{to:?} goes outside the unit (0..{w} x 0..{d} m)");
    let len = (to[0] - from[0]).hypot(to[1] - from[1]);
    anyhow::ensure!(len > EPS, "{what}: segment has zero length");
    Ok(())
}

fn validate_type(t: &UnitType) -> anyhow::Result<TypeGeom<'_>> {
    check_id("unit_type", &t.id)?;
    let what = format!("unit_type {:?}", t.id);
    anyhow::ensure!(
        t.width_m.is_finite() && t.depth_m.is_finite() && t.width_m > 0.0 && t.depth_m > 0.0,
        "{what}: width_m and depth_m must be positive"
    );
    let (w, d) = (t.width_m, t.depth_m);
    let mut ids = HashSet::new();
    let mut rooms = Vec::new();
    for (i, r) in t.rooms.iter().enumerate() {
        let id = r.id.clone().ok_or_else(|| anyhow::anyhow!("{what}: room #{} has no id", i + 1))?;
        let rw = format!("{what} room {id:?}");
        check_id(&rw, &id)?;
        anyhow::ensure!(ids.insert(id.clone()), "{rw}: id used twice in this unit type");
        let poly = area_poly(&rw, r, w, d)?;
        rooms.push((id.clone(), r.name.clone().unwrap_or(id), poly));
    }
    for p in &t.points {
        let pw = format!("{what} point {:?}", p.id);
        check_id(&pw, &p.id)?;
        anyhow::ensure!(ids.insert(p.id.clone()), "{pw}: id already used by a room or point");
        finite(&pw, &p.at)?;
        anyhow::ensure!(inside(p.at, w, d), "{pw}: at {:?} is outside the unit (0..{w} x 0..{d} m)", p.at);
        normalize_point_macs(&pw, p.mac.as_deref(), &p.bssids)?;
    }
    let mut fixed = Vec::new();
    for (i, f) in t.fixed.iter().enumerate() {
        let name = f.name.clone().or_else(|| f.id.clone()).unwrap_or_else(|| format!("fixed #{}", i + 1));
        let fw = format!("{what} fixed area #{}", i + 1);
        fixed.push((name, area_poly(&fw, f, w, d)?));
    }
    for (i, wall) in t.walls.iter().enumerate() {
        let ww = format!("{what} wall #{}", i + 1);
        validate_segment(&ww, wall.from, wall.to, w, d)?;
        if let Some(th) = wall.thickness_cm {
            anyhow::ensure!(th.is_finite() && th > 0.0 && th <= 200.0, "{ww}: thickness_cm must be between 0 and 200");
        }
    }
    for (i, door) in t.doors.iter().enumerate() {
        let dw = format!("{what} door #{}", i + 1);
        validate_segment(&dw, door.from, door.to, w, d)?;
    }
    Ok(TypeGeom { t, rooms, fixed })
}

/// Turns a parsed site file into a [`Site`]: unit types, then buildings and their units, then
/// extra points, then the plan. The first invalid entry stops it with an error that names it.
pub(super) fn resolve(file: SiteFile) -> anyhow::Result<Site> {
    let mut types: HashMap<&str, TypeGeom<'_>> = HashMap::new();
    for t in &file.unit_type {
        let g = validate_type(t)?;
        anyhow::ensure!(types.insert(t.id.as_str(), g).is_none(), "unit_type {:?} is defined twice", t.id);
    }

    let mut units = Vec::new();
    let mut points: BTreeMap<String, ResolvedPoint> = BTreeMap::new();
    let mut building_ids = HashSet::new();
    // Next free x per (building, floor) for automatic placement.
    let mut next_x: HashMap<(String, i32), f64> = HashMap::new();
    for b in &file.building {
        check_id("building", &b.id)?;
        anyhow::ensure!(building_ids.insert(b.id.as_str()), "building {:?} is defined twice", b.id);
        let mut unit_ids = HashSet::new();
        for u in &b.units {
            let uw = format!("building {:?} unit {:?}", b.id, u.id);
            check_id(&uw, &u.id)?;
            anyhow::ensure!(unit_ids.insert(u.id.as_str()), "{uw}: unit id used twice in this building");
            let g = types.get(u.type_id.as_str()).ok_or_else(|| anyhow::anyhow!("{uw}: unknown unit type {:?}", u.type_id))?;
            let origin = match u.at {
                Some(a) => {
                    finite(&uw, &a)?;
                    a
                }
                None => {
                    let x = next_x.entry((b.id.clone(), u.floor)).or_insert(0.0);
                    let o = [*x, 0.0];
                    *x += g.t.width_m + UNIT_GAP_M;
                    o
                }
            };
            units.push(resolve_unit(&b.id, u, g, origin, &mut points)?);
        }
    }
    drop(types);

    for x in &file.point {
        resolve_extra_point(x, &mut units, &mut points)?;
    }
    let plan = resolve_plan(&file.plan, &points)?;
    Ok(Site { file, units, points, plan })
}

/// The rooms and fixed areas of a unit of type `g`, moved to site coordinates by `tf`.
fn unit_areas(prefix: &str, g: &TypeGeom<'_>, tf: impl Fn([f64; 2]) -> [f64; 2]) -> (Vec<ResolvedArea>, Vec<ResolvedArea>) {
    let rooms: Vec<ResolvedArea> = g
        .rooms
        .iter()
        .map(|(id, name, poly)| {
            let poly: Vec<[f64; 2]> = poly.iter().map(|p| tf(*p)).collect();
            let c = centroid(&poly);
            ResolvedArea { id: Some(id.clone()), full_id: Some(format!("{prefix}/{id}")), name: name.clone(), poly, centroid: c }
        })
        .collect();
    let fixed: Vec<ResolvedArea> = g
        .fixed
        .iter()
        .map(|(name, poly)| {
            let poly: Vec<[f64; 2]> = poly.iter().map(|p| tf(*p)).collect();
            let c = centroid(&poly);
            ResolvedArea { id: None, full_id: None, name: name.clone(), poly, centroid: c }
        })
        .collect();
    (rooms, fixed)
}

/// Adds the points of one unit to `points`: one per room (at its centroid), then the named
/// points of the unit type. Returns their full ids in that order.
fn unit_points(
    b_id: &str,
    u: &Unit,
    g: &TypeGeom<'_>,
    origin: [f64; 2],
    rooms: &[ResolvedArea],
    points: &mut BTreeMap<String, ResolvedPoint>,
) -> anyhow::Result<Vec<String>> {
    let tf = |p: [f64; 2]| -> [f64; 2] { [origin[0] + p[0], origin[1] + p[1]] };
    let prefix = format!("{b_id}/{}", u.id);
    let room_of = |p: [f64; 2]| rooms.iter().find(|r| contains(&r.poly, p)).and_then(|r| r.full_id.clone());
    let mut ids = Vec::new();
    for r in rooms {
        let (Some(id), Some(full)) = (&r.id, &r.full_id) else {
            continue;
        };
        points.insert(
            full.clone(),
            ResolvedPoint {
                id: full.clone(),
                building: b_id.to_string(),
                unit: u.id.clone(),
                point: id.clone(),
                name: r.name.clone(),
                kind: PointKind::Room,
                floor: u.floor,
                x: r.centroid[0],
                y: r.centroid[1],
                room: Some(full.clone()),
                mac: None,
                bssids: Vec::new(),
                notes: None,
            },
        );
        ids.push(full.clone());
    }
    for p in &g.t.points {
        let full = format!("{prefix}/{}", p.id);
        let pw = format!("unit_type {:?} point {:?}", g.t.id, p.id);
        let (mac, bssids) = normalize_point_macs(&pw, p.mac.as_deref(), &p.bssids)?;
        let at = tf(p.at);
        points.insert(
            full.clone(),
            ResolvedPoint {
                id: full.clone(),
                building: b_id.to_string(),
                unit: u.id.clone(),
                point: p.id.clone(),
                name: p.name.clone().unwrap_or_else(|| p.id.clone()),
                kind: p.kind,
                floor: u.floor,
                x: at[0],
                y: at[1],
                room: room_of(at),
                mac,
                bssids,
                notes: p.notes.clone(),
            },
        );
        ids.push(full);
    }
    Ok(ids)
}

/// One unit of building `b_id` at `origin`: its areas, points, walls and doors in site
/// coordinates. Adds its points to `points`.
fn resolve_unit(
    b_id: &str,
    u: &Unit,
    g: &TypeGeom<'_>,
    origin: [f64; 2],
    points: &mut BTreeMap<String, ResolvedPoint>,
) -> anyhow::Result<ResolvedUnit> {
    let tf = |p: [f64; 2]| -> [f64; 2] { [origin[0] + p[0], origin[1] + p[1]] };
    let (rooms, fixed) = unit_areas(&format!("{b_id}/{}", u.id), g, tf);
    let ids = unit_points(b_id, u, g, origin, &rooms, points)?;
    let walls =
        g.t.walls
            .iter()
            .map(|wall| WallView { from: tf(wall.from), to: tf(wall.to), material: wall.material, thickness_cm: wall.thickness_cm })
            .collect();
    let doors =
        g.t.doors
            .iter()
            .map(|door| DoorView {
                from: tf(door.from),
                to: tf(door.to),
                swing: door.swing,
                kind: door.kind,
                label: door.label.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
            })
            .collect();
    Ok(ResolvedUnit {
        building: b_id.to_string(),
        id: u.id.clone(),
        label: u.label.clone().unwrap_or_else(|| u.id.clone()),
        type_id: u.type_id.clone(),
        floor: u.floor,
        origin,
        size: [g.t.width_m, g.t.depth_m],
        rooms,
        fixed,
        walls,
        doors,
        points: ids,
    })
}

/// One `[[point]]` entry: a point with a full id and unit coordinates.
fn resolve_extra_point(x: &ExtraPoint, units: &mut [ResolvedUnit], points: &mut BTreeMap<String, ResolvedPoint>) -> anyhow::Result<()> {
    let what = format!("point {:?}", x.id);
    let parts: Vec<&str> = x.id.split('/').collect();
    let [bid, uid, pid] = parts.as_slice() else {
        anyhow::bail!("{what}: id must be <building>/<unit>/<point>");
    };
    check_id(&what, pid)?;
    anyhow::ensure!(!points.contains_key(&x.id), "{what}: id already used by a room or point");
    let u = units
        .iter_mut()
        .find(|u| u.building == *bid && u.id == *uid)
        .ok_or_else(|| anyhow::anyhow!("{what}: no unit {uid:?} in building {bid:?}"))?;
    finite(&what, &x.at)?;
    anyhow::ensure!(
        inside(x.at, u.size[0], u.size[1]),
        "{what}: at {:?} is outside the unit (0..{} x 0..{} m)",
        x.at,
        u.size[0],
        u.size[1]
    );
    let at = [u.origin[0] + x.at[0], u.origin[1] + x.at[1]];
    let room = u.rooms.iter().find(|r| contains(&r.poly, at)).and_then(|r| r.full_id.clone());
    let (mac, bssids) = normalize_point_macs(&what, x.mac.as_deref(), &x.bssids)?;
    points.insert(
        x.id.clone(),
        ResolvedPoint {
            id: x.id.clone(),
            building: bid.to_string(),
            unit: uid.to_string(),
            point: pid.to_string(),
            name: x.name.clone().unwrap_or_else(|| pid.to_string()),
            kind: x.kind,
            floor: u.floor,
            x: at[0],
            y: at[1],
            room,
            mac,
            bssids,
            notes: x.notes.clone(),
        },
    );
    u.points.push(x.id.clone());
    Ok(())
}

/// The `[[plan]]` entries: every point exists, is planned once and has valid hours and note.
fn resolve_plan(defs: &[PlanDef], points: &BTreeMap<String, ResolvedPoint>) -> anyhow::Result<Vec<PlanEntry>> {
    let mut plan = Vec::with_capacity(defs.len());
    let mut planned = HashSet::new();
    for (i, e) in defs.iter().enumerate() {
        let what = format!("plan #{} (point {:?})", i + 1, e.point);
        anyhow::ensure!(points.contains_key(&e.point), "{what}: no such point in this site");
        anyhow::ensure!(planned.insert(e.point.as_str()), "{what}: point is planned twice");
        anyhow::ensure!(
            e.hours.is_finite() && e.hours > 0.0 && e.hours <= PLAN_MAX_HOURS,
            "{what}: hours must be more than 0 and at most {PLAN_MAX_HOURS}"
        );
        let note = e.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
        if let Some(n) = note {
            anyhow::ensure!(
                n.chars().count() <= 200 && !n.chars().any(char::is_control),
                "{what}: note must be at most 200 characters without control characters"
            );
        }
        plan.push(PlanEntry { point: e.point.clone(), hours: e.hours, note: note.map(str::to_string) });
    }
    Ok(plan)
}
