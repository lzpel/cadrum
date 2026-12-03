//! The BRep reader must ignore bytes past its own payload — that is what lets the
//! color trailer live there.

use cadrum::{Color, DVec3, Solid, Step, Unit, WriteAssembly};

fn test_box() -> Vec<Solid> {
	vec![Solid::cube(DVec3::ZERO, DVec3::ONE)]
}

#[test]
fn read_brep_with_trailing_garbage() {
	let shape = test_box();

	// Write valid BRep binary
	let mut buf = Vec::new();
	cadrum::Solid::write_brep(&shape, &mut buf).expect("write_brep should succeed");
	let brep_len = buf.len();
	assert!(brep_len > 0);

	// Append 1 KB of garbage
	buf.extend_from_slice(&[0xAB; 1024]);
	assert_eq!(buf.len(), brep_len + 1024);

	// Read back — should succeed despite trailing garbage
	let result = cadrum::Solid::read_brep(&mut buf.as_slice());
	match &result {
		Ok(solids) => {
			assert!(!solids.is_empty(), "should read at least one solid");
			let vol = solids[0].volume();
			assert!((vol - 1.0).abs() < 1e-6, "unit box volume should be ~1.0, got {}", vol);
			println!("BINARY: OK — read {} solid(s), volume={:.6}, brep_len={}, total={}", solids.len(), vol, brep_len, brep_len + 1024);
		}
		Err(e) => {
			println!("FAILED — {:?} (brep_len={}, total={})", e, brep_len, brep_len + 1024);
			panic!("read_brep failed with trailing garbage: {:?}", e);
		}
	}
}

#[test]
fn step_color_lossless() {
	// Color space policy: STEP and Color share one color space, so a round trip changes no bit.
	let colors = [Color::from("#336699"), Color::from("#f00"), Color { r: 0.0123457, g: 0.7654321, b: 0.03 }];
	let solids: Vec<Solid> = colors.iter().enumerate().map(|(i, &c)| Solid::cube(DVec3::splat(2.0 * i as f64), DVec3::splat(2.0 * i as f64 + 1.0)).color(c)).collect();
	let mut buf = Vec::new();
	Solid::write_step(&solids, &mut buf, Default::default()).unwrap();
	// STEP wraps long lines, so an entity's values may span two lines.
	let text = String::from_utf8_lossy(&buf).replace(['\r', '\n'], "");
	let written: Vec<Color> = text
		.split("COLOUR_RGB('',")
		.skip(1)
		.map(|rest| {
			let v: Vec<f32> = rest[..rest.find(')').unwrap()].split(',').map(|x| x.trim().parse().unwrap()).collect();
			Color { r: v[0], g: v[1], b: v[2] }
		})
		.collect();
	assert_eq!(written, [colors[0], colors[2]], "COLOUR_RGB holds Color unconverted; #f00 is pre-defined");
	let read = Solid::read_step(&mut buf.as_slice(), Default::default()).unwrap();
	let got: Vec<Color> = read.iter().map(|s| s.colormap()[&s.id()]).collect();
	assert_eq!(got, colors);
}

fn write(solids: &[Solid], step: Step) -> Vec<u8> {
	let mut buf = Vec::new();
	Solid::write_step(solids, &mut buf, step).unwrap();
	buf
}

#[test]
fn step_shallow_solids_share_one_definition() {
	let lead = Solid::cylinder(0.2, DVec3::Z).color("#c0c0c0");
	let leads: Vec<Solid> = (0..16).map(|i| lead.shallow().translate(DVec3::X * i as f64)).collect();

	let assembly = write(&leads, Step::default());
	let text = String::from_utf8_lossy(&assembly);
	assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 1, "one definition for all instances");
	assert_eq!(text.matches("NEXT_ASSEMBLY_USAGE_OCCURRENCE(").count(), 16, "one placement per instance");
	assert_eq!(text.matches("STYLED_ITEM(").count(), 1, "the shared definition is styled once");

	let flat = write(&leads, Step { assembly: WriteAssembly::Off, ..Default::default() });
	assert_eq!(String::from_utf8_lossy(&flat).matches("MANIFOLD_SOLID_BREP(").count(), 16);
	assert!(assembly.len() * 3 < flat.len(), "assembly {} vs flat {}", assembly.len(), flat.len());

	let read = Solid::read_step(&mut assembly.as_slice(), Default::default()).unwrap();
	assert_eq!(read.len(), 16);
	assert!(read.iter().all(|s| s.id() == read[0].id()), "instancing survives the round trip");
	assert!(read.iter().all(|s| s.colormap().get(&s.id()) == Some(&Color::from("#c0c0c0"))));
	let mut xs: Vec<f64> = read.iter().map(|s| s.center().x).collect();
	xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
	assert!(xs.iter().enumerate().all(|(i, x)| (x - i as f64).abs() < 1e-9), "placements survive: {xs:?}");
}

#[test]
fn step_single_solid_stays_flat_by_default() {
	let buf = write(&test_box(), Step::default());
	assert_eq!(String::from_utf8_lossy(&buf).matches("NEXT_ASSEMBLY_USAGE_OCCURRENCE(").count(), 0);
}

#[test]
fn step_unit_is_attached_on_write_and_converted_on_read() {
	let solids = vec![Solid::cube(DVec3::ZERO, DVec3::new(1.0, 2.0, 3.0))];
	let size = |unit: Unit, buf: &[u8]| Solid::read_step(&mut &*buf, Step { unit, ..Default::default() }).unwrap()[0].bounding_box()[1];
	// bounding_box pads each side by 1e-7 whatever the scale.
	let near = |a: DVec3, b: DVec3| (a - b).length() < 1e-6 + 1e-9 * b.length();

	let metres = write(&solids, Step { unit: Unit::Meter, ..Default::default() });
	let text = String::from_utf8_lossy(&metres).replace(['\r', '\n'], "");
	assert!(text.contains("SI_UNIT($,.METRE.)"), "the file declares metres");
	assert!(text.contains("CARTESIAN_POINT('',(0.,0.,3.))"), "writing converts no value");

	assert!(near(size(Unit::Meter, &metres), DVec3::new(1.0, 2.0, 3.0)), "same unit: values are kept");
	assert!(near(size(Unit::Millimeter, &metres), DVec3::new(1000.0, 2000.0, 3000.0)), "metres read as millimetres");
	assert!(near(size(Unit::Centimeter, &metres), DVec3::new(100.0, 200.0, 300.0)), "metres read as centimetres");

	let inches = write(&solids, Step { unit: Unit::Inch, ..Default::default() });
	assert!(near(size(Unit::Inch, &inches), DVec3::new(1.0, 2.0, 3.0)));
	assert!(near(size(Unit::Millimeter, &inches), DVec3::new(25.4, 50.8, 76.2)), "inches read as millimetres");

	let millimetres = write(&solids, Step::default());
	assert!(near(size(Unit::Millimeter, &millimetres), DVec3::new(1.0, 2.0, 3.0)), "the default round trip is unchanged");
	assert!(near(size(Unit::Meter, &millimetres), DVec3::new(0.001, 0.002, 0.003)), "millimetres read as metres");
}
