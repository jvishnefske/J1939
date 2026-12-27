//! Frames built by `j1939::protocol` and the identifier / address tables.

use j1939::protocol;
use j1939::transport::BroadcastTransport;
use j1939::{
    Frame, FrameBuilder, Id, IdBuilder, NameBuilder, SourceAddress, PDU_NOT_AVAILABLE, PGN,
};

#[test]
fn request_frame_asks_for_a_pgn() {
    let frame = protocol::request(0x21, 0x80, PGN::AddressClaimed);
    assert_eq!(frame.id().pgn(), PGN::Request);
    assert_eq!(frame.id().destination_address(), Some(0x21));
    assert_eq!(frame.id().source_address(), 0x80);
    assert_eq!(frame.pdu(), &[0x00, 0xEE, 0x00]);
    assert_eq!(frame.len(), 3);
    assert_eq!(protocol::request_from_pdu(frame.pdu()), PGN::AddressClaimed);
}

fn name() -> j1939::Name {
    NameBuilder::default()
        .identity_number(0x0B_CDEF)
        .manufacturer_code(0x123)
        .function_instance(1)
        .ecu_instance(2)
        .function(0x81)
        .vehicle_system(0x10)
        .vehicle_system_instance(3)
        .industry_group(2)
        .arbitrary_address(true)
        .build()
}

#[test]
fn address_claimed_broadcasts_the_name() {
    let frame = protocol::address_claimed(0x42, &name());
    assert_eq!(frame.id().pgn(), PGN::AddressClaimed);
    assert_eq!(frame.id().destination_address(), Some(PDU_NOT_AVAILABLE));
    assert_eq!(frame.id().source_address(), 0x42);
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(frame.pdu());
    assert_eq!(j1939::Name::from_bytes(bytes), name());
}

#[test]
fn acknowledgement_names_the_acknowledged_pgn() {
    let frame = protocol::acknowledgement(0x10, PGN::Request);
    assert_eq!(frame.id().pgn(), PGN::AcknowledgmentMessage);
    assert_eq!(frame.id().source_address(), 0x10);
    let pdu = frame.pdu();
    assert_eq!(pdu[0], 0x01, "control byte: negative acknowledgement");
    assert_eq!(&pdu[1..5], &[PDU_NOT_AVAILABLE; 4]);
    assert_eq!(PGN::from_le_bytes([pdu[5], pdu[6], pdu[7]]), PGN::Request);
}

#[test]
fn commanded_address_is_a_three_frame_broadcast() {
    let frames = protocol::commanded_address(0x01, &name(), 0x99);
    assert_eq!(
        frames[0].id().pgn(),
        PGN::TransportProtocolConnectionManagement
    );
    assert_eq!(frames[1].id().pgn(), PGN::TransportProtocolDataTransfer);
    assert_eq!(frames[2].id().pgn(), PGN::TransportProtocolDataTransfer);
    assert_eq!(frames[1].pdu()[0], 1, "first data packet");
    assert_eq!(frames[2].pdu()[0], 2, "second data packet");

    // A receiver reassembles the NAME followed by the new address.
    let mut rx = BroadcastTransport::new(0x00, PGN::Other(0));
    assert!(rx.is_empty());
    for frame in &frames {
        rx.from_frame(frame);
    }
    assert_eq!(rx.len(), 9);
    assert!(!rx.is_empty());
    assert_eq!(&rx.data()[..8], &name().to_bytes());
    assert_eq!(rx.data()[8], 0x99);
    assert_eq!(rx.as_ref(), rx.data());
}

#[test]
fn every_source_address_round_trips() {
    for raw in 0..=u8::MAX {
        let sa = SourceAddress::from(raw);
        assert_eq!(u8::from(sa), raw, "{sa:?}");
    }
    assert_eq!(SourceAddress::from(0x00), SourceAddress::Engine1);
    assert_eq!(SourceAddress::from(0xFE), SourceAddress::Null);
    assert_eq!(SourceAddress::from(0xFF), SourceAddress::Global);
}

#[test]
fn every_pgn_round_trips() {
    for raw in 0..=0x3_FFFF_u32 {
        let pgn = PGN::from(raw);
        assert_eq!(u32::from(pgn), raw, "{pgn:?}");
        assert_eq!(PGN::from_le_bytes(pgn.to_le_bytes()), pgn);
    }
    assert_eq!(PGN::from(59_904), PGN::Request);
    assert_eq!(PGN::from(65_280), PGN::ProprietaryB(65_280));
    assert_eq!(
        PGN::from(0x4_0000 | 59_904),
        PGN::Request,
        "only 18 bits count"
    );
}

#[test]
fn ids_and_frames_render_for_logs() {
    let pdu1 = IdBuilder::from_pgn(PGN::Request)
        .priority(6)
        .sa(0x7A)
        .da(0x68)
        .build();
    assert_eq!(pdu1.to_string(), "[18EA687A] Prio: 6 PGN: 59904 DA: 0x68");

    let pdu2 = Id::new(0x0CF0_0400);
    assert_eq!(pdu2.destination_address(), None);
    assert_eq!(pdu2.to_string(), "[0CF00400] Prio: 3 PGN: 61444");

    let frame = Frame::new(pdu2, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(frame.len(), 8);
    assert!(!frame.is_empty());
    assert_eq!(
        frame.to_string(),
        "[0CF00400] Prio: 3 PGN: 61444    [01, 02, 03, 04, 05, 06, 07, 08]"
    );
    let raw = Frame::from_raw(0x0CF0_0400, [8; 8]);
    assert_eq!(raw.id(), &pdu2);
    assert_eq!(raw.as_ref(), &[8; 8]);

    let empty = FrameBuilder::new(pdu2).build();
    assert!(empty.is_empty());
}

#[test]
fn names_render_for_logs() {
    let text = name().to_string();
    assert!(
        text.starts_with("Identity number: 0xBCDEF; Manufacturer code: 0x123;"),
        "{text}"
    );
    assert!(
        text.ends_with("Industry group: 2; Arbitrary address: true"),
        "{text}"
    );
}

#[test]
fn diagnostic_message_renders_lamps_and_spn() {
    use j1939::diagnostic::{FlashStatus, LampStatus, Message1};

    let dm1 = Message1 {
        protect_lamp: Some(LampStatus::Off),
        amber_warning_lamp: Some(LampStatus::On),
        red_stop_lamp: None,
        malfunction_indicator_lamp: Some(LampStatus::Off),
        protect_lamp_flash: Some(FlashStatus::Slow),
        amber_warning_lamp_flash: Some(FlashStatus::Fast),
        red_stop_lamp_flash: None,
        malfunction_indicator_lamp_flash: None,
        suspect_parameter_number: 100,
        failure_mode_identifier: 1,
        spn_conversion_method: 0,
        occurrence_count: 3,
    };
    let text = dm1.to_string();
    assert!(
        text.starts_with(
            "Protect Lamp: Some(Off), Amber Warning Lamp: Some(On), Red Stop Lamp: None"
        ),
        "{text}"
    );
    assert!(
        text.contains("Suspect Parameter Number: 100, Failure Mode Identifier: 1"),
        "{text}"
    );
    assert!(text.ends_with("Occurrence Count: 3"), "{text}");
    let decoded = Message1::from_pdu(&dm1.to_pdu());
    assert_eq!(decoded.amber_warning_lamp, Some(LampStatus::On));
    assert_eq!(decoded.suspect_parameter_number, 100);
    assert_eq!(decoded.occurrence_count, 3);
}
