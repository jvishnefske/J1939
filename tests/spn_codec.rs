//! Property tests for the SPN message codecs in `j1939::spn`.

use j1939::spn::*;

/// PDUs covering every byte value in every position (a deterministic
/// xorshift sweep) plus the J1939 "not available" / "error" patterns.
fn sample_pdus() -> impl Iterator<Item = [u8; 8]> {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let sweep = (0..512).map(move |_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x.to_le_bytes()
    });
    [[0x00; 8], [0xFF; 8], [0xFE; 8], [0xFA; 8], [0x7D; 8]]
        .into_iter()
        .chain(sweep)
}

/// Decoding then encoding a PDU yields its canonical form. The scaled fields
/// truncate, so a value may drift by a resolution step on the next pass, but
/// repeated decode/encode passes must settle on a fixed point within a few
/// passes (no oscillation, no runaway). Every decoded message must also
/// render with its field labels.
macro_rules! canonical_round_trip {
    ($($test:ident: $ty:ident, $label:literal;)*) => {$(
        #[test]
        fn $test() {
            for pdu in sample_pdus() {
                let mut current = $ty::from_pdu(&pdu).to_pdu();
                let mut passes = 0;
                loop {
                    let next = $ty::from_pdu(&current).to_pdu();
                    if next == current {
                        break;
                    }
                    passes += 1;
                    assert!(
                        passes < 8,
                        "{} does not settle for {:02X?}: {:02X?} -> {:02X?}",
                        stringify!($ty),
                        pdu,
                        current,
                        next
                    );
                    current = next;
                }
                let text = $ty::from_pdu(&pdu).to_string();
                assert!(text.contains($label), "{text}");
            }
        }
    )*};
}

canonical_round_trip! {
    eec1: ElectronicEngineController1Message, "Torque mode";
    eec2: ElectronicEngineController2Message, "Accelerator pedal 1 low idle switch";
    eec3: ElectronicEngineController3Message, "Nominal friction percent torque";
    tsc1: TorqueSpeedControl1Message, "Override control mode";
    ambient_conditions: AmbientConditionsMessage, "Barometric pressure";
    vehicle_position: VehiclePositionMessage, "Latitude";
    fuel_economy: FuelEconomyMessage, "Fuel rate";
    engine_fluid_level_pressure1: EngineFluidLevelPressure1Message, "Fuel delivery pressure";
    fuel_consumption: FuelConsumptionMessage, "Trip fuel";
    vehicle_distance: VehicleDistanceMessage, "Trip distance";
    ecu_history: ECUHistoryMessage, "Total ECU distance";
    cab_illumination: CabIlluminationMessage, "Illumination brightness percent";
    fan_drive: FanDriveMessage, "Estimated percent fan speed";
    shutdown: ShutdownMessage, "Idle shutdown has shutdown engine";
    power_takeoff_information: PowerTakeoffInformationMessage, "Power takeoff oil temperature";
    engine_temperature1: EngineTemperature1Message, "Engine coolant temperature";
    inlet_exhaust_conditions1: InletExhaustConditions1Message, "Particulate trap inlet pressure";
    ebc1: ElectronicBrakeController1Message, "ASR engine control active";
    tank_information1: TankInformation1Message, "Catalyst tank level";
    vehicle_electrical_power: VehicleElectricalPowerMessage, "Net battery current";
    engine_fluid_level_pressure2: EngineFluidLevelPressure2Message, "Injection control pressure";
}

#[test]
fn all_not_available_decodes_to_no_values() {
    let none = [0xFF; 8];
    let eec1 = ElectronicEngineController1Message::from_pdu(&none);
    assert_eq!(eec1.engine_torque_mode, None);
    assert_eq!(eec1.driver_demand, None);
    assert_eq!(eec1.rpm, None);
    assert_eq!(eec1.source_addr, None);
    assert_eq!(eec1.starter_mode, None);
    let encoded = eec1.to_pdu();
    // The 4-bit mode fields re-encode as "not available" (0b1111).
    assert_eq!(encoded[0] & 0x0F, 0x0F);
    assert_eq!(encoded[6] & 0x0F, 0x0F);
    assert_eq!(&encoded[1..6], &none[1..6]);

    let distance = VehicleDistanceMessage::from_pdu(&none);
    assert_eq!(distance.to_pdu(), none);
    assert_eq!(CabIlluminationMessage::from_pdu(&none).to_pdu(), none);
}

#[test]
fn time_date_decodes_the_spn_resolutions() {
    // 30 s (0.25 s/bit), 45 min, 13 h, month 6, day 15 (0.25 d/bit), 2024.
    let pdu = [120, 45, 13, 6, 60, 39, 0xFF, 0xFF];
    let td = TimeDate::from_pdu(&pdu);
    assert_eq!(
        (td.year, td.month, td.day, td.hour, td.minute, td.second),
        (2024, 6, 15, 13, 45, 30)
    );
    assert_eq!(td.to_pdu(), pdu);
}

#[test]
fn time_date_round_trips_through_chrono() {
    use chrono::TimeZone;

    let dt = chrono::Utc
        .with_ymd_and_hms(2031, 12, 31, 23, 59, 58)
        .single()
        .expect("valid date");
    let td = TimeDate::from_date_time(&dt);
    let decoded = TimeDate::from_pdu(&td.to_pdu());
    assert_eq!(decoded.as_date_time().single(), Some(dt));

    let invalid = TimeDate::from_pdu(&[0, 0, 0, 13, 4, 39, 0xFF, 0xFF]);
    assert_eq!(invalid.month, 13);
    assert!(invalid.as_date_time().single().is_none(), "month 13");
}
