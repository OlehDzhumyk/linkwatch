//! Spec §5.3: the hop class table, with the order cases (spec §9 item 9).

use super::*;

fn ip(a: [u8; 4]) -> Ipv4Addr {
    Ipv4Addr::from(a)
}

fn home() -> HopCtx {
    HopCtx { gateway: Some(ip([192, 168, 0, 1])), subnet: Some((ip([192, 168, 0, 42]), 24)), isp_hop: Some(ip([198, 51, 100, 1])) }
}

#[test]
fn each_class_of_the_table() {
    let rows: [([u8; 4], HopClass); 16] = [
        ([192, 168, 0, 1], HopClass::Gateway),
        ([192, 168, 0, 7], HopClass::Lan),
        ([198, 51, 100, 1], HopClass::IspHop),
        ([100, 64, 0, 1], HopClass::Cgnat),
        ([100, 127, 255, 254], HopClass::Cgnat),
        ([10, 53, 39, 41], HopClass::Private),
        ([172, 16, 0, 1], HopClass::Private),
        ([192, 168, 1, 1], HopClass::Private),
        ([169, 254, 1, 1], HopClass::Private),
        ([127, 0, 0, 1], HopClass::Private),
        ([198, 51, 100, 2], HopClass::Private), // documentation: not global
        ([198, 18, 0, 1], HopClass::Private),   // benchmarking
        ([0, 1, 2, 3], HopClass::Private),
        ([100, 128, 0, 1], HopClass::Public), // just above 100.64.0.0/10
        ([9, 9, 9, 9], HopClass::Public),
        ([62, 40, 112, 1], HopClass::Public),
    ];
    for (a, want) in rows {
        assert_eq!(hop_class(ip(a), &home()), want, "{a:?}");
    }
}

/// Order 1 wins over order 4: a gateway inside the CGNAT range (a carrier router as the gateway)
/// is `gateway`, so its address is not stored.
#[test]
fn a_gateway_inside_a_cgnat_range_is_the_gateway() {
    let gw = ip([100, 72, 0, 1]);
    let ctx = HopCtx { gateway: Some(gw), subnet: Some((ip([100, 72, 0, 9]), 24)), isp_hop: None };
    assert_eq!(hop_class(gw, &ctx), HopClass::Gateway);
    assert_eq!(hop_class(ip([100, 72, 0, 5]), &ctx), HopClass::Lan, "order 2 before 4: same subnet");
    assert_eq!(hop_class(ip([100, 72, 1, 5]), &ctx), HopClass::Cgnat);
    assert!(!hop_class(gw, &ctx).keeps_addr());
}

/// Order 3 wins over order 5: an ISP hop in a private range (cable 10.x) is `isp_hop` and keeps
/// its address; the same address without a known ISP hop is `private` and does not.
#[test]
fn an_isp_hop_in_a_private_range_is_the_isp_hop() {
    let hop = ip([10, 53, 39, 41]);
    let known = HopCtx { isp_hop: Some(hop), ..home() };
    assert_eq!(hop_class(hop, &known), HopClass::IspHop);
    assert!(hop_class(hop, &known).keeps_addr());
    let unknown = HopCtx { isp_hop: None, ..home() };
    assert_eq!(hop_class(hop, &unknown), HopClass::Private, "the ISP hop is not known yet (spec §7)");
    assert!(!hop_class(hop, &unknown).keeps_addr());
}

/// Order 1 wins over order 2 and 3: the gateway in its own subnet, also when it is named the ISP hop.
#[test]
fn the_gateway_wins_over_the_subnet_and_the_isp_hop() {
    let gw = ip([192, 168, 0, 1]);
    let ctx = HopCtx { isp_hop: Some(gw), ..home() };
    assert_eq!(hop_class(gw, &ctx), HopClass::Gateway);
}

#[test]
fn no_context_still_hides_private_addresses() {
    let none = HopCtx::default();
    assert_eq!(hop_class(ip([192, 168, 0, 1]), &none), HopClass::Private);
    assert_eq!(hop_class(ip([100, 64, 0, 1]), &none), HopClass::Cgnat);
    assert_eq!(hop_class(ip([9, 9, 9, 9]), &none), HopClass::Public);
}

#[test]
fn only_isp_hop_and_public_keep_the_address() {
    let keep: Vec<HopClass> = [
        HopClass::Gateway,
        HopClass::Lan,
        HopClass::IspHop,
        HopClass::Cgnat,
        HopClass::Private,
        HopClass::Public,
        HopClass::None,
        HopClass::Other,
    ]
    .into_iter()
    .filter(|c| c.keeps_addr())
    .collect();
    assert_eq!(keep, [HopClass::IspHop, HopClass::Public]);
}
