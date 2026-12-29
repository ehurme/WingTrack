use super::*;
use crate::model::{LocationSource, SensorKind};
use crate::table::Table;

fn tbl(name: &str, s: &str) -> Table {
    Table::from_str(name, s).expect("table")
}

#[test]
fn wildcloud_nanofox_30days() {
    let csv = "Device,Time (UTC),Position,Radius (m) (Source/Status),Sequence Number,Base Stations (ID, RSSI, Reps),\
VeDBA sum 0 min ago,VeDBA sum 36 min ago,VeDBA sum 72 min ago,VeDBA sum 108 min ago,VeDBA sum 144 min ago,\
Average temperature 0 min ago,Average temperature 36 min ago,Average temperature 72 min ago,Average temperature 108 min ago,Average temperature 144 min ago,\
Min pressure of last 3 hrs (mbar),Min temperature of last 3 hrs (°C)\n\
ABC1,\"14.06.2025, 21:00:00\",\"47.70, 9.10\",7000 (2/1),12,\"4A1F,-118,2;3B22,-101,1\",900,800,700,60,50,30,29,28,15,14,920.5,>10\n\
ABC1,\"15.06.2025, 00:00:00\",\"47.50, 8.80\",1500 (2/1),13,,40,40,40,40,40,14,14,14,14,14,965.0,>5 / <=10\n";
    let t = tbl("wc.csv", csv);
    assert_eq!(rank(&t)[0].0, "wildcloud-nanofox-30days");
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "wildcloud-nanofox-30days");
    let tr = &out.tracks[0];
    assert_eq!(tr.id, "ABC1");
    assert_eq!(tr.tag, "NanoFox");
    assert_eq!(tr.fixes.len(), 2);
    let f = &tr.fixes[0];
    assert_eq!(f.source, LocationSource::SigfoxAtlas);
    assert_eq!(f.error_m, Some(7000.0));
    assert!((f.lat - 47.70).abs() < 1e-9);
    assert_eq!(f.activity, Some(2510.0));
    assert!(f.alt_m.unwrap() > 700.0, "920 hPa ~ 800 m");
    assert!(f.extra.iter().any(|(k, v)| k == "max_rssi" && v == "-101"));
    assert_eq!(
        tr.sensors
            .iter()
            .filter(|s| s.kind == SensorKind::Vedba)
            .count(),
        10
    );
    // Steps computed: ~ 33 km SW
    let g = &tr.fixes[1];
    assert!(g.step_m.unwrap() > 25_000.0);
    assert!(g.bearing_deg.unwrap() > 200.0 && g.bearing_deg.unwrap() < 260.0);
}

#[test]
fn wildcloud_fsp_and_tinyfox_detect() {
    let fsp = "Device,Time (UTC),Position,Radius (m) (Source/Status),VeDBA sum 0 min ago,Pressure 0 min ago,Pressure 36 min ago,Pressure 72 min ago,Min temperature of last 3 hrs (°C),Max temperature of last 3 hrs (°C)\n\
X,\"01.09.2025, 03:00:00\",\"46.0, 7.0\",3000 (1/1),500,955.2,930.1,940.0,12.5,31.0\n";
    let t = tbl("fsp.csv", fsp);
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "wildcloud-nanofox-fsp");
    let f = &out.tracks[0].fixes[0];
    assert_eq!(f.pressure_hpa, Some(955.2));
    assert_eq!(f.alt_source, Some(AltitudeSource::PressureInstant));
    assert_eq!(
        out.tracks[0]
            .sensors
            .iter()
            .filter(|s| s.kind == SensorKind::Pressure)
            .count(),
        3
    );

    let tiny = "Device,Time (UTC),Position,Radius (m) (Source/Status),Total VeDBA,24h Active (%),24h Min. Temperature (°C),24h Max. Temperature (°C),24h Min. Pressure (mbar)\n\
T1,\"01.09.2025, 12:00:00\",\"47.0, 9.0\",2500 (1/1),1000,5,8,30,960\n\
T1,\"02.09.2025, 12:00:00\",\"46.5, 8.4\",2500 (1/1),1600,12,9,32,930\n";
    let t = tbl("tiny.csv", tiny);
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "wildcloud-tinyfox");
    let tr = &out.tracks[0];
    assert_eq!(tr.tag, "TinyFox");
    assert_eq!(tr.fixes[0].activity, None);
    assert_eq!(
        tr.fixes[1].activity,
        Some(600.0),
        "cumulative → daily difference"
    );
    assert_eq!(
        tr.fixes[1].alt_source,
        Some(AltitudeSource::PressureWindowMin)
    );
}

#[test]
fn movebank_sigfox_long_format() {
    let csv = "event-id,visible,timestamp,location-long,location-lat,sigfox-computed-location-radius,sensor-type,individual-local-identifier,tag-local-identifier,barometric-pressure,external-temperature,vedba\n\
1,true,2025-09-01 03:00:00.000,9.0,47.0,5000,sigfox-geolocation,Bat_A,1B2C,,,\n\
2,true,2025-09-01 02:30:00.000,,,,barometric,Bat_A,1B2C,925,,\n\
3,true,2025-09-01 01:00:00.000,,,,barometric,Bat_A,1B2C,960,,\n\
4,true,2025-09-01 02:00:00.000,,,,accessory-measurements,Bat_A,1B2C,,,800\n\
5,true,2025-09-01 06:00:00.000,8.5,46.6,2000,sigfox-geolocation,Bat_A,1B2C,,,\n";
    let t = tbl("mb.csv", csv);
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "movebank-sigfox");
    let tr = &out.tracks[0];
    assert_eq!(tr.id, "Bat_A");
    assert_eq!(tr.fixes.len(), 2);
    assert_eq!(tr.fixes[0].error_m, Some(5000.0));
    // 3-h minimum pressure from separate sensor rows
    assert_eq!(tr.fixes[0].pressure_hpa, Some(925.0));
    assert!(tr.sensors.iter().any(|s| s.kind == SensorKind::Vedba));
}

#[test]
fn movebank_gps() {
    let csv = "event-id,visible,timestamp,location-long,location-lat,ground-speed,heading,height-above-ellipsoid,gps:hdop,individual-local-identifier,individual-taxon-canonical-name\n\
1,true,2024-05-01 10:00:00.000,8.0,47.0,10.5,180,500,1.2,Stork1,Ciconia ciconia\n\
2,true,2024-05-01 10:05:00.000,8.0,46.97,11,182,520,0.9,Stork1,Ciconia ciconia\n\
3,false,2024-05-01 10:10:00.000,8.0,46.94,11,182,520,0.9,Stork1,Ciconia ciconia\n";
    let t = tbl("gps.csv", csv);
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "movebank-gps");
    let tr = &out.tracks[0];
    assert_eq!(tr.fixes.len(), 2);
    assert_eq!(tr.species.as_deref(), Some("Ciconia ciconia"));
    assert_eq!(tr.fixes[0].reported_speed_ms, Some(10.5));
    assert_eq!(tr.fixes[1].alt_source, Some(AltitudeSource::Gps));
    assert!((tr.fixes[0].error_m.unwrap() - 6.0).abs() < 1e-4);
}

#[test]
fn ctt_gps() {
    let csv = "id (imei),alias,Time of Fix,Lat,Lng,Altitude,Speed,COG,HDOP,VDOP,Satellite Count,Fix Time,Error,Nav Type,Activity Index,Battery,Temp\n\
861,Bird-1,2024-04-02 08:00:00,40.1,-75.2,120,20,45,1.1,1.5,9,22,0,3,50,3950,18\n\
861,Bird-1,2024-04-02 10:00:00,0,0,0,0,0,0,0,0,90,1,1,0,3950,18\n\
861,Bird-1,2024-04-02 12:00:00,40.3,-75.0,300,0,0,1.0,1.4,8,25,0,3,10,3940,20\n";
    let t = tbl("ctt.csv", csv);
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "ctt-gps");
    let tr = &out.tracks[0];
    assert_eq!(tr.id, "861");
    assert_eq!(tr.fixes.len(), 2, "failed fix dropped");
    assert!(
        (tr.fixes[0].reported_speed_ms.unwrap() - 10.29).abs() < 0.01,
        "knots → m/s"
    );
    assert!(!out.warnings.is_empty());
}

#[test]
fn ctt_legacy_header() {
    let csv = "GPS_YYYY-MM-DD_HH:MM:SS,Latitude,Longitude,Altitude,Speed,Course,Hdop,Satellites\n\
2023-05-01 12:00:00,51.0,4.0,30,0,0,1.0,7\n2023-05-01 14:00:00,51.1,4.1,40,5,20,1.0,7\n";
    let t = tbl("CTT-123.csv", csv);
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "ctt-gps");
    assert_eq!(out.tracks[0].id, "CTT-123");
}

#[test]
fn generic_flattened_r_with_imported_era5() {
    let csv = "individual_local_identifier,timestamp,lat,lon,vedba_sum,min_pressure,era5_u100,era5_v100,wind_support_flight\n\
N1,2025-09-01T03:00:00Z,47.0,9.0,1200,930,3.0,-4.0,2.5\n\
N1,2025-09-02T03:00:00Z,46.5,8.3,800,950,1.0,1.0,-0.5\n";
    let t = tbl("flat.csv", csv);
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "generic");
    let f = &out.tracks[0].fixes[0];
    assert_eq!(f.weather.level, Some("imported"));
    assert_eq!(f.weather.wind_support, Some(2.5));
    assert!((f.weather.wind_speed.unwrap() - 5.0).abs() < 1e-5);
    assert!(f.alt_m.is_some());
}

#[test]
fn force_override_and_unknown() {
    let t = tbl("x.csv", "a,b\n1,2\n");
    assert!(parse(&t, None).is_err());
    let csv = "individual_local_identifier,timestamp,lat,lon\nA,2025-01-01 00:00:00,1,2\n";
    let t = tbl("y.csv", csv);
    let (_, id) = parse(&t, Some("generic")).unwrap();
    assert_eq!(id, "generic");
    assert!(parse(&t, Some("nope")).is_err());
}

#[test]
fn demo_files_parse() {
    for (name, csv) in crate::demo::all() {
        let t = tbl(name, &csv);
        let (out, id) = parse(&t, None).unwrap_or_else(|e| panic!("{name}: {e}"));
        let expect = if name.contains("nanofox") {
            "wildcloud-nanofox-30days"
        } else if name.contains("tinyfox") {
            "wildcloud-tinyfox"
        } else {
            "ctt-gps"
        };
        assert_eq!(id, expect, "{name}");
        assert!(out.tracks.iter().all(|tr| tr.fixes.len() > 5), "{name}");
    }
}

#[test]
fn wildcloud_fsp_unit_suffixed_headers() {
    // Real Wildcloud export layout: ';' delimited, units appended to the bin headers.
    let csv = "Device;Time (UTC);Raw Data;Position;Radius (m) (Source/Status);Sequence Number;LQI;Link Quality;Operator Name;Country Code;Base Stations (ID, RSSI, Reps);\
VeDBA sum 144 min ago (m/s²);VeDBA sum 108 min ago (m/s²);VeDBA sum 72 min ago (m/s²);VeDBA sum 36 min ago (m/s²);VeDBA sum 0 min ago (m/s²);\
Pressure 144 min ago (mbar);Pressure 108 min ago (mbar);Pressure 72 min ago (mbar);Pressure 36 min ago (mbar);Pressure 0 min ago (mbar);\
Min Temperature of last 3 hrs (°C);Max Temperature of last 3 hrs (°C)\n\
9EA1C8;12.09.2026, 20:40:01;403d36373ca4abcddfe7101c;45.590026, 12.865482;9800 (2/1);221;Good;2;SIGFOX_Italy_EIT_Smart;380;2778, -129, 3 | 276E, -113, 1;6364.123584;6065.805291;5369.729274;5469.168705;5966.365860;914.6;925.0;975.7;1002.5;1014.4;16;28\n\
9ECED1;23.08.2026, 17:17:10;076000;45.929724, 13.27686;12800 (2/1);62;Limit;0;SIGFOX_Italy_EIT_Smart;380;215F, -142, 1;N/A;N/A;N/A;N/A;N/A;N/A;N/A;N/A;N/A;N/A;N/A;N/A\n";
    let t = tbl("14_09_2026_records_Friuli.csv", csv);
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "wildcloud-nanofox-fsp");
    let tr = out.tracks.iter().find(|t| t.id == "9EA1C8").unwrap();
    let count = |k| tr.sensors.iter().filter(|s| s.kind == k).count();
    assert_eq!(count(SensorKind::Vedba), 5);
    assert_eq!(count(SensorKind::Pressure), 5);
    assert_eq!(count(SensorKind::Temperature), 2);
    let f = &tr.fixes[0];
    assert_eq!(f.pressure_hpa, Some(1014.4));
    assert_eq!(f.alt_source, Some(AltitudeSource::PressureInstant));
    assert!((f.activity.unwrap() - 29235.19).abs() < 0.1);
    // Short raw payload with N/A sensors still yields a fix.
    let g = out.tracks.iter().find(|t| t.id == "9ECED1").unwrap();
    assert_eq!(g.fixes.len(), 1);
}

#[test]
fn ctt_detections_export() {
    // Layout of a CTT detections export (crowd-sourced phones and a receiver).
    let csv = "source,receiver_id,tag_id,time_utc,lat,lon,conf,rssi,payload\n\
crowd_sourced,,45B7D4D6,2026-09-18T13:45:36.000Z,47.691696,9.187442,74,,\n\
crowd_sourced,,45B7D4D6,2026-09-18T14:13:53.000Z,47.689634,9.186385,74,,\n\
crowd_sourced,,45B7D4D6,2026-09-18T14:13:53.000Z,47.689636,9.186389,60,,\n\
crowd_sourced,,45B7D4D6,2026-09-19T21:49:47.000Z,50.224306,8.885031,59,,\n\
node,V30B01,573B8D0E,2026-09-28T20:46:13.000Z,47.086377,10.690864,56,-92,ab01\n\
node,V30B01,573B8D0E,2026-09-28T21:26:25.000Z,,,62,-95,\n";
    let t = tbl("2026-3508_detections_export290626.csv", csv);
    assert_eq!(rank(&t)[0].0, "ctt-detections");
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "ctt-detections");
    assert_eq!(out.tracks.len(), 2);
    let a = &out.tracks[0];
    assert_eq!(a.id, "45B7D4D6");
    assert_eq!(a.tag, "CTT detections");
    assert_eq!(a.fixes.len(), 3, "same-second detections merged");
    let m = &a.fixes[1];
    assert_eq!(m.source, LocationSource::Bluetooth);
    assert_eq!(m.error_m, Some(67.0), "mean conf of the merged detections");
    assert_eq!(a.fixes[0].error_m, Some(74.0));
    assert!((m.lat - 47.689635).abs() < 1e-9 && (m.lon - 9.186387).abs() < 1e-9);
    assert!(
        m.extra
            .iter()
            .any(|(k, v)| k == "detections_merged" && v == "2")
    );
    assert!(m.extra.iter().any(|(k, v)| k == "conf_m" && v == "74 60"));
    assert!(
        m.extra
            .iter()
            .any(|(k, v)| k == "detection_source" && v == "crowd_sourced")
    );
    // Overnight flight Konstanz -> Frankfurt area: a real step with a heading.
    assert!(a.fixes[2].step_m.unwrap() > 250_000.0);
    let b = &out.tracks[1];
    assert_eq!(b.fixes.len(), 1, "detection without position skipped");
    assert!(
        b.fixes[0]
            .extra
            .iter()
            .any(|(k, v)| k == "receiver_id" && v == "V30B01")
    );
    assert!(
        b.fixes[0]
            .extra
            .iter()
            .any(|(k, v)| k == "rssi_max" && v == "-92")
    );
    assert_eq!(out.warnings.len(), 2);
}

#[test]
fn movebank_gps_barometric_height_is_metres_not_hpa() {
    let csv = "timestamp,location-lat,location-long,barometric-height,individual-local-identifier\n\
               2024-09-20 12:00:00,47.5,9.0,500.0,bird1\n\
               2024-09-20 12:10:00,999.0,9.0,500.0,bird1\n";
    let t = Table::from_str("mb.csv", csv).unwrap();
    let (out, id) = parse(&t, None).unwrap();
    assert_eq!(id, "movebank-gps");
    assert_eq!(out.tracks[0].fixes.len(), 1, "out-of-range lat dropped");
    assert_eq!(out.tracks[0].fixes[0].alt_m, Some(500.0));
    assert!(out.tracks[0].fixes[0].pressure_hpa.is_none());
}
