//! Behaviour tests for the profile toolpath (A2, A6).

use cam_geom::{Contour, Point2};
use cam_model::{CutoutParams, Job, OriginCorner, Tab, TabKind};
use cam_move::{Move, Point3};
use cam_ops::{cutout, profile, CutoutRequest, ProfileRequest, ToolSpec, ToolpathError};
use cam_ops::{ProfileParams, ProfileSide};
use cam_units::Length;

fn rectangle(width: f64, height: f64) -> Contour {
  Contour::from_points(
    &[
      Point2::new(0.0, 0.0),
      Point2::new(width, 0.0),
      Point2::new(width, height),
      Point2::new(0.0, height),
    ],
    true,
  )
  .expect("rectangle")
}

fn shifted_rectangle(x: f64, y: f64, width: f64, height: f64) -> Contour {
  Contour::from_points(
    &[
      Point2::new(x, y),
      Point2::new(x + width, y),
      Point2::new(x + width, y + height),
      Point2::new(x, y + height),
    ],
    true,
  )
  .expect("rectangle")
}

/// A CCW contour with a CW semicircular notch of `radius` cut into its right edge.
fn notched_contour(radius: f64) -> Contour {
  Contour::new(
    vec![
      cam_geom::Vertex::corner(Point2::new(0.0, 0.0)),
      cam_geom::Vertex::corner(Point2::new(10.0, 0.0)),
      cam_geom::Vertex::corner(Point2::new(10.0, 4.0)),
      cam_geom::Vertex::new(Point2::new(10.0, 4.0 + 2.0 * radius), -1.0),
      cam_geom::Vertex::corner(Point2::new(10.0, 8.0 + 2.0 * radius)),
      cam_geom::Vertex::corner(Point2::new(0.0, 8.0 + 2.0 * radius)),
    ],
    true,
  )
  .expect("notched contour")
}

fn circle(radius: f64) -> Contour {
  Contour::new(
    vec![
      cam_geom::Vertex::new(Point2::new(radius, 0.0), 1.0),
      cam_geom::Vertex::new(Point2::new(-radius, 0.0), 1.0),
    ],
    true,
  )
  .expect("circle")
}

fn job_with(origin: OriginCorner, height: f64) -> Job {
  Job {
    origin,
    width: Length::from_mm(100.0),
    height: Length::from_mm(height),
    ..Job::default_sheet()
  }
}

fn tool() -> ToolSpec {
  ToolSpec {
    number: 1,
    diameter: Length::from_mm(6.0),
    included_angle: None,
    feed_rate: 100.0,
    plunge_rate: 30.0,
    spindle_speed: 18_000,
  }
}

fn params(side: ProfileSide, cut_depth: f64, pass_depth: f64) -> ProfileParams {
  ProfileParams {
    side,
    allowance: Length::ZERO,
    pass_depth: Length::from_mm(pass_depth),
    start_depth: Length::ZERO,
    cut_depth: Length::from_mm(cut_depth),
    lead_in: Length::ZERO,
    lead_out: Length::ZERO,
    extracut_length: Length::ZERO,
    tabs: Vec::new(),
  }
}

fn run(contour: &Contour, params: &ProfileParams, job: &Job) -> Vec<Move> {
  profile(&ProfileRequest {
    contour,
    params,
    tool: &tool(),
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
    job,
  })
  .expect("toolpath computes")
}

/// Z values of the plunge that opens each pass: a vertical feed straight after a rapid.
///
/// A tab drop is also a vertical feed, but it follows a cutting move, not a rapid, so it is not a
/// new pass.
fn plunge_depths(moves: &[Move]) -> Vec<f64> {
  let mut depths = Vec::new();
  let mut previous = Point3::ORIGIN;
  let mut after_rapid = false;
  for movement in moves {
    let destination = movement.destination();
    if let Move::Feed { .. } = movement {
      if after_rapid
        && destination
          .xy()
          .is_near(previous.xy(), cam_geom::TolerancePolicy::uniform(1.0e-9))
        && destination.z.mm() < previous.z.mm()
      {
        depths.push(destination.z.mm());
      }
    }
    after_rapid = matches!(movement, Move::Rapid { .. });
    previous = destination;
  }
  depths
}

/// Destinations of cutting moves at a given Z.
fn cutting_points(moves: &[Move], z: f64) -> Vec<Point2> {
  moves
    .iter()
    .filter(|movement| {
      matches!(movement, Move::Feed { .. } | Move::Arc { .. })
        && (movement.destination().z.mm() - z).abs() < 1.0e-9
    })
    .map(|movement| movement.destination().xy())
    .collect()
}

fn bounds_of(points: &[Point2]) -> (f64, f64, f64, f64) {
  let mut min_x = f64::INFINITY;
  let mut min_y = f64::INFINITY;
  let mut max_x = f64::NEG_INFINITY;
  let mut max_y = f64::NEG_INFINITY;
  for point in points {
    min_x = min_x.min(point.x);
    min_y = min_y.min(point.y);
    max_x = max_x.max(point.x);
    max_y = max_y.max(point.y);
  }
  (min_x, min_y, max_x, max_y)
}

#[test]
fn passes_chunk_the_cut_depth_including_the_remainder() {
  // The spec's example: 20 mm deep with a 6 mm pass depth is 6, 12, 18 and 20.
  let contour = rectangle(100.0, 50.0);
  let request = params(ProfileSide::Outside, 20.0, 6.0);
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );
  assert_eq!(plunge_depths(&moves), vec![-6.0, -12.0, -18.0, -20.0]);
}

#[test]
fn start_depth_shifts_the_first_pass() {
  let contour = rectangle(100.0, 50.0);
  let mut request = params(ProfileSide::Outside, 9.0, 3.0);
  request.start_depth = Length::from_mm(3.0);
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );
  assert_eq!(plunge_depths(&moves), vec![-6.0, -9.0]);
}

#[test]
fn every_pass_retracts_to_safe_z() {
  let contour = rectangle(100.0, 50.0);
  let job = job_with(OriginCorner::BottomLeft, 100.0);
  let request = params(ProfileSide::Outside, 12.0, 6.0);
  let moves = run(&contour, &request, &job);
  let retracts = moves
    .iter()
    .filter(|movement| matches!(movement, Move::Retract { .. }))
    .count();
  assert_eq!(retracts, 2, "one retract per pass");
  for movement in &moves {
    if let Move::Retract { to } = movement {
      assert_eq!(
        to.z,
        cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM)
      );
    }
  }
}

#[test]
fn an_outside_profile_offsets_by_the_tool_radius() {
  let contour = rectangle(100.0, 50.0);
  let request = params(ProfileSide::Outside, 6.0, 6.0);
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );
  let points = cutting_points(&moves, -6.0);
  let (min_x, min_y, max_x, max_y) = bounds_of(&points);
  assert!((min_x + 3.0).abs() < 1.0e-6, "min_x {min_x}");
  assert!((min_y + 3.0).abs() < 1.0e-6, "min_y {min_y}");
  assert!((max_x - 103.0).abs() < 1.0e-6, "max_x {max_x}");
  assert!((max_y - 53.0).abs() < 1.0e-6, "max_y {max_y}");
}

#[test]
fn an_inside_profile_shrinks_by_the_tool_radius() {
  let contour = rectangle(100.0, 50.0);
  let request = params(ProfileSide::Inside, 6.0, 6.0);
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );
  let points = cutting_points(&moves, -6.0);
  let (min_x, min_y, max_x, max_y) = bounds_of(&points);
  assert!((min_x - 3.0).abs() < 1.0e-6, "min_x {min_x}");
  assert!((max_x - 97.0).abs() < 1.0e-6, "max_x {max_x}");
  assert!((min_y - 3.0).abs() < 1.0e-6);
  assert!((max_y - 47.0).abs() < 1.0e-6);
}

#[test]
fn an_allowance_widens_the_offset() {
  let contour = rectangle(100.0, 50.0);
  let mut request = params(ProfileSide::Outside, 6.0, 6.0);
  request.allowance = Length::from_mm(1.5);
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );
  let (min_x, _, max_x, _) = bounds_of(&cutting_points(&moves, -6.0));
  assert!((min_x + 4.5).abs() < 1.0e-6, "min_x {min_x}");
  assert!((max_x - 104.5).abs() < 1.0e-6, "max_x {max_x}");
}

#[test]
fn an_on_profile_follows_the_vector_exactly() {
  let contour = rectangle(100.0, 50.0);
  let request = params(ProfileSide::On, 6.0, 6.0);
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );
  let (min_x, min_y, max_x, max_y) = bounds_of(&cutting_points(&moves, -6.0));
  assert!((min_x).abs() < 1.0e-9);
  assert!((min_y).abs() < 1.0e-9);
  assert!((max_x - 100.0).abs() < 1.0e-9);
  assert!((max_y - 50.0).abs() < 1.0e-9);
}

#[test]
fn a_circular_contour_keeps_its_arcs() {
  // A2 in the toolpath layer: no tessellation on the way to the emitter.
  let contour = circle(20.0);
  let request = params(ProfileSide::Outside, 6.0, 6.0);
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );
  let arcs: Vec<f64> = moves
    .iter()
    .filter_map(|movement| match movement {
      Move::Arc { center, to, .. } => Some(center.distance_to(to.xy())),
      _ => None,
    })
    .collect();
  assert!(!arcs.is_empty(), "arcs must survive the profile strategy");
  for radius in arcs {
    assert!((radius - 23.0).abs() < 1.0e-6, "radius {radius}");
  }
}

#[test]
fn tabs_lift_only_on_passes_below_the_keep_level() {
  let contour = rectangle(100.0, 50.0);
  let mut request = params(ProfileSide::Outside, 18.0, 6.0);
  request.tabs = vec![Tab {
    position: 0.25,
    width: Length::from_mm(10.0),
    height: Length::from_mm(3.0),
  }];
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );

  // Passes run at -6, -12 and -18; the tab keeps material from -15 upwards, so only the final pass
  // has to lift, and it lifts by exactly the tab height.
  let lifted: Vec<f64> = moves
    .iter()
    .filter(|movement| matches!(movement, Move::Feed { .. } | Move::Arc { .. }))
    .map(|movement| movement.destination().z.mm())
    .filter(|z| (z - -15.0).abs() < 1.0e-9)
    .collect();
  assert_eq!(
    lifted,
    vec![-15.0, -15.0],
    "the tab runs from the lift to the drop, at exactly pass depth plus tab height"
  );
  assert_eq!(plunge_depths(&moves), vec![-6.0, -12.0, -18.0]);
}

#[test]
fn the_lifted_stretch_is_as_wide_as_the_tab() {
  let contour = rectangle(100.0, 50.0);
  let mut request = params(ProfileSide::Outside, 6.0, 6.0);
  request.tabs = vec![Tab {
    position: 0.10,
    width: Length::from_mm(12.0),
    height: Length::from_mm(2.0),
  }];
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );

  let mut lifted_length = 0.0;
  let mut previous: Option<Point3> = None;
  for movement in &moves {
    let destination = movement.destination();
    if let Some(from) = previous {
      let raised = (destination.z.mm() - -4.0).abs() < 1.0e-9;
      if raised && (from.z.mm() - destination.z.mm()).abs() < 1.0e-9 {
        lifted_length += from.xy().distance_to(destination.xy());
      }
    }
    previous = Some(destination);
  }
  assert!(
    (lifted_length - 12.0).abs() < 0.05,
    "lifted {lifted_length} mm of a 12 mm tab"
  );
}

#[test]
fn a_tab_straddling_the_start_of_the_contour_is_handled() {
  let contour = rectangle(100.0, 50.0);
  let mut request = params(ProfileSide::Outside, 6.0, 6.0);
  request.tabs = vec![Tab {
    position: 0.0,
    width: Length::from_mm(10.0),
    height: Length::from_mm(2.0),
  }];
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );
  let lifted_moves = moves
    .iter()
    .filter(|movement| (movement.destination().z.mm() - -4.0).abs() < 1.0e-9)
    .count();
  assert!(
    lifted_moves >= 3,
    "wrap-around tab produces lifts on both ends"
  );
}

#[test]
fn the_extracut_lead_lifts_over_a_tab_that_only_partly_covers_the_closing_stretch() {
  let contour = rectangle(100.0, 50.0);
  let job = job_with(OriginCorner::BottomLeft, 100.0);
  let mut params = params(ProfileSide::Outside, 6.0, 6.0);
  // Horizontal cutting segments: every feed or arc that actually travels, with the position the
  // move starts from. Vertical plunges and tab lifts are left out, but they still update the
  // position the next cutting move starts from.
  let cutting_segments = |moves: &[Move]| -> Vec<(Point3, Point3)> {
    let mut segments = Vec::new();
    let mut previous: Option<Point3> = None;
    for movement in moves {
      let destination = movement.destination();
      if let Some(from) = previous {
        if matches!(movement, Move::Feed { .. } | Move::Arc { .. })
          && from.xy().distance_to(destination.xy()) > 1.0e-9
        {
          segments.push((from, destination));
        }
      }
      previous = Some(destination);
    }
    segments
  };

  // The plain single pass covers the offset contour exactly once, move for move, so its cutting
  // segments chain into the whole perimeter and the first one starts on the closing point.
  let plain = run(&contour, &params, &job);
  let plain_segments = cutting_segments(&plain);
  let total: f64 = plain_segments
    .iter()
    .map(|(from, to)| from.xy().distance_to(to.xy()))
    .sum();
  let closing = plain_segments[0].0;

  // A tab centred 1 mm before the closing point splits into a span `[total - 5, total]`, which
  // only partly covers the stretch `[total - 6, total]` the extracut lead travels. The lead has
  // to break at the tab edge and rise to the tab lift inside the span, not cut through it at
  // full depth (O17 review, R3-002).
  params.tabs = vec![Tab {
    position: (total - 1.0) / total,
    width: Length::from_mm(8.0),
    height: Length::from_mm(2.0),
  }];
  params.extracut_length = Length::from_mm(6.0);
  let extended = run(&contour, &params, &job);
  let lead_segments = cutting_segments(&extended);

  // The stretch before the tab is not lifted: the lead's first piece still cuts at full depth.
  assert!(
    (lead_segments[0].0.z.mm() - -6.0).abs() < 1.0e-9
      && (lead_segments[0].1.z.mm() - -6.0).abs() < 1.0e-9,
    "the lead cuts at depth before the tab: {:?}",
    lead_segments[0]
  );
  // And the piece that ends on the closing point sits at the tab lift, not at full depth: the
  // lead does not cut through the tab span on its way in.
  let lead_end = lead_segments
    .iter()
    .find(|(_, to)| to.xy().distance_to(closing.xy()) < 1.0e-6)
    .expect("the lead still ends on the closing point")
    .1;
  assert!(
    (lead_end.z.mm() - -4.0).abs() < 1.0e-9,
    "the lead rises to the tab lift inside the span instead of cutting through it: {lead_end:?}"
  );
}

#[test]
fn leads_run_along_the_start_tangent_and_out_again() {
  let contour = rectangle(100.0, 50.0);
  let mut request = params(ProfileSide::Outside, 6.0, 6.0);
  request.lead_in = Length::from_mm(5.0);
  request.lead_out = Length::from_mm(4.0);
  let moves = run(
    &contour,
    &request,
    &job_with(OriginCorner::BottomLeft, 100.0),
  );

  // rapid to the lead-in origin, plunge there, then the lead-in feed onto the contour.
  let plunge_index = moves
    .iter()
    .position(|movement| matches!(movement, Move::Feed { .. }))
    .expect("a plunge");
  let approach = moves[plunge_index].destination().xy();
  let contour_start = moves[plunge_index + 1].destination().xy();
  assert!(
    (approach.distance_to(contour_start) - 5.0).abs() < 1.0e-6,
    "lead-in length was {}",
    approach.distance_to(contour_start)
  );
  // The lead-out is a parameter of this request too, and asserting only that *a* retract exists
  // would pass with lead_out set to anything, including zero.
  let retract_index = moves
    .iter()
    .rposition(|movement| matches!(movement, Move::Retract { .. }))
    .expect("a retract");
  assert!(
    retract_index >= 2,
    "the retract follows the contour and its lead-out"
  );
  let contour_end = moves[retract_index - 2].destination().xy();
  let departure = moves[retract_index - 1].destination().xy();
  assert!(
    (departure.distance_to(contour_end) - 4.0).abs() < 1.0e-6,
    "lead-out length was {}",
    departure.distance_to(contour_end)
  );
}

#[test]
fn a_top_left_origin_flips_y_at_the_machine_boundary() {
  let contour = rectangle(100.0, 50.0);
  let request = params(ProfileSide::On, 6.0, 6.0);
  let moves = run(&contour, &request, &job_with(OriginCorner::TopLeft, 100.0));
  let points = cutting_points(&moves, -6.0);
  let (_, min_y, _, max_y) = bounds_of(&points);
  // Document y in [0, 50] becomes machine y in [50, 100] for a 100 mm tall job.
  assert!((min_y - 50.0).abs() < 1.0e-9, "min_y {min_y}");
  assert!((max_y - 100.0).abs() < 1.0e-9, "max_y {max_y}");
}

#[test]
fn a_centred_origin_maps_to_the_job_centre() {
  let contour = rectangle(100.0, 50.0);
  let request = params(ProfileSide::On, 6.0, 6.0);
  let moves = run(&contour, &request, &job_with(OriginCorner::Center, 100.0));
  let (min_x, min_y, max_x, max_y) = bounds_of(&cutting_points(&moves, -6.0));
  // A 100 x 100 job with a centred origin puts document (0..100, 0..50) at
  // machine (-50..50, -50..0).
  assert!((min_x + 50.0).abs() < 1.0e-9);
  assert!((max_x - 50.0).abs() < 1.0e-9);
  assert!((min_y + 50.0).abs() < 1.0e-9);
  assert!((max_y).abs() < 1.0e-9);
}

#[test]
fn an_open_contour_is_refused() {
  let contour =
    Contour::from_points(&[Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)], false).expect("line");
  let request = params(ProfileSide::Outside, 6.0, 6.0);
  let error = profile(&ProfileRequest {
    contour: &contour,
    params: &request,
    tool: &tool(),
    job: &job_with(OriginCorner::BottomLeft, 100.0),
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect_err("must refuse");
  assert!(matches!(error, ToolpathError::OpenContour), "{error:?}");
}

#[test]
fn a_zero_diameter_tool_is_refused() {
  let contour = rectangle(100.0, 50.0);
  let request = params(ProfileSide::Outside, 6.0, 6.0);
  let mut bad_tool = tool();
  bad_tool.diameter = Length::ZERO;
  let error = profile(&ProfileRequest {
    contour: &contour,
    params: &request,
    tool: &bad_tool,
    job: &job_with(OriginCorner::BottomLeft, 100.0),
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect_err("must refuse");
  assert!(
    matches!(error, ToolpathError::InvalidToolDiameter),
    "{error:?}"
  );
}

#[test]
fn a_tool_too_big_for_the_feature_is_refused_not_silently_cut() {
  let contour = rectangle(4.0, 4.0);
  let request = params(ProfileSide::Inside, 6.0, 6.0);
  let error = profile(&ProfileRequest {
    contour: &contour,
    params: &request,
    tool: &tool(),
    job: &job_with(OriginCorner::BottomLeft, 100.0),
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect_err("must refuse");
  assert!(
    matches!(error, ToolpathError::OffsetCollapsed { .. }),
    "{error:?}"
  );
}

#[test]
fn a_non_positive_pass_depth_is_refused() {
  let contour = rectangle(100.0, 50.0);
  let request = params(ProfileSide::Outside, 6.0, 0.0);
  let error = profile(&ProfileRequest {
    contour: &contour,
    params: &request,
    tool: &tool(),
    job: &job_with(OriginCorner::BottomLeft, 100.0),
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect_err("must refuse");
  assert!(
    matches!(error, ToolpathError::InvalidPassDepth),
    "{error:?}"
  );
}

#[test]
fn a_cut_depth_above_the_start_depth_is_refused() {
  let contour = rectangle(100.0, 50.0);
  let mut request = params(ProfileSide::Outside, 6.0, 3.0);
  request.start_depth = Length::from_mm(8.0);
  let error = profile(&ProfileRequest {
    contour: &contour,
    params: &request,
    tool: &tool(),
    job: &job_with(OriginCorner::BottomLeft, 100.0),
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect_err("must refuse");
  assert!(
    matches!(error, ToolpathError::InvalidDepthRange { .. }),
    "{error:?}"
  );
}

#[test]
fn out_of_range_tab_positions_are_refused() {
  let contour = rectangle(100.0, 50.0);
  let mut request = params(ProfileSide::Outside, 6.0, 6.0);
  request.tabs = vec![Tab {
    position: 1.0,
    width: Length::from_mm(5.0),
    height: Length::from_mm(2.0),
  }];
  let error = profile(&ProfileRequest {
    contour: &contour,
    params: &request,
    tool: &tool(),
    job: &job_with(OriginCorner::BottomLeft, 100.0),
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect_err("must refuse");
  assert!(
    matches!(error, ToolpathError::TabOutOfRange { .. }),
    "{error:?}"
  );
}

fn cutout_params(
  margin: f64,
  cut_depth: f64,
  pass_depth: f64,
  tabs: Vec<Tab>,
  tab_kind: TabKind,
) -> CutoutParams {
  CutoutParams {
    margin: Length::from_mm(margin),
    tabs,
    tab_kind,
    pass_depth: Length::from_mm(pass_depth),
    cut_depth: Length::from_mm(cut_depth),
    cut_interiors: false,
    extracut_length: Length::ZERO,
    mouse_bite_diameter: Length::from_mm(0.8),
    mouse_bite_pitch: Length::from_mm(1.6),
  }
}

fn small_board() -> Job {
  Job {
    width: Length::from_mm(100.0),
    height: Length::from_mm(50.0),
    thickness: Length::from_mm(1.6),
    origin: OriginCorner::BottomLeft,
    side_up: cam_model::BoardSideUp::Top,
  }
}

#[test]
fn cutout_profiles_the_board_outline_on_the_outside() {
  let job = small_board();
  let outline = job.outline();
  let params = cutout_params(0.0, 6.0, 6.0, Vec::new(), TabKind::Straight);
  let moves = cutout(&CutoutRequest {
    contours: &[outline],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  let points = cutting_points(&moves, -6.0);
  let (min_x, min_y, max_x, max_y) = bounds_of(&points);
  // 100x50 mm board: outside cut with a 6 mm tool offsets by 3 mm.
  assert!((min_x + 3.0).abs() < 1.0e-6, "min_x {min_x}");
  assert!((min_y + 3.0).abs() < 1.0e-6, "min_y {min_y}");
  assert!((max_x - 103.0).abs() < 1.0e-6, "max_x {max_x}");
  assert!((max_y - 53.0).abs() < 1.0e-6, "max_y {max_y}");
}

#[test]
fn cutout_applies_margin_outside_the_board_outline() {
  let job = small_board();
  let outline = job.outline();
  let params = cutout_params(2.0, 6.0, 6.0, Vec::new(), TabKind::Straight);
  let moves = cutout(&CutoutRequest {
    contours: &[outline],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  let (min_x, _, max_x, _) = bounds_of(&cutting_points(&moves, -6.0));
  // 3 mm tool radius + 2 mm margin outside the 0..100 board.
  assert!((min_x + 5.0).abs() < 1.0e-6, "min_x {min_x}");
  assert!((max_x - 105.0).abs() < 1.0e-6, "max_x {max_x}");
}

#[test]
fn cutout_with_zero_pass_depth_makes_a_single_pass() {
  let job = Job::default_sheet();
  let outline = job.outline();
  let params = cutout_params(0.0, 4.0, 0.0, Vec::new(), TabKind::Straight);
  let moves = cutout(&CutoutRequest {
    contours: &[outline],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  assert_eq!(plunge_depths(&moves), vec![-4.0]);
}

#[test]
fn cutout_chunks_depth_into_passes() {
  let job = Job::default_sheet();
  let outline = job.outline();
  let params = cutout_params(0.0, 5.0, 2.0, Vec::new(), TabKind::Straight);
  let moves = cutout(&CutoutRequest {
    contours: &[outline],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  assert_eq!(plunge_depths(&moves), vec![-2.0, -4.0, -5.0]);
}

#[test]
fn cutout_tabs_lift_to_keep_the_piece_held() {
  let job = Job::default_sheet();
  let outline = job.outline();
  let params = cutout_params(
    0.0,
    6.0,
    3.0,
    vec![Tab {
      position: 0.25,
      width: Length::from_mm(10.0),
      height: Length::from_mm(2.0),
    }],
    TabKind::Straight,
  );
  let moves = cutout(&CutoutRequest {
    contours: &[outline],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  // Passes at -3 and -6; the tab keeps material from -4 upwards, so the final pass lifts by 2 mm.
  let lifted: Vec<f64> = moves
    .iter()
    .filter(|movement| matches!(movement, Move::Feed { .. } | Move::Arc { .. }))
    .map(|movement| movement.destination().z.mm())
    .filter(|z| (z - -4.0).abs() < 1.0e-9)
    .collect();
  assert_eq!(
    lifted,
    vec![-4.0, -4.0],
    "the final pass lifts over the tab to leave the bridge"
  );
  assert_eq!(plunge_depths(&moves), vec![-3.0, -6.0]);
}

#[test]
fn cutout_mouse_bite_tabs_cut_through_and_drill_perforations() {
  let job = Job::default_sheet();
  let outline = job.outline();
  let params = cutout_params(
    0.0,
    6.0,
    3.0,
    vec![Tab {
      position: 0.25,
      width: Length::from_mm(10.0),
      height: Length::from_mm(2.0),
    }],
    TabKind::MouseBites,
  );
  let request = CutoutRequest {
    contours: &[outline],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  };
  let moves = cutout(&request).expect("cutout computes");
  // The routing path cuts through at full depth: no lift over the tab span.
  let lifted: Vec<f64> = moves
    .iter()
    .filter(|movement| matches!(movement, Move::Feed { .. } | Move::Arc { .. }))
    .map(|movement| movement.destination().z.mm())
    .filter(|z| (z - -4.0).abs() < 1.0e-9)
    .collect();
  assert!(
    lifted.is_empty(),
    "mouse-bite tabs are held by drilled perforations, not by lifting the profile: {lifted:?}"
  );

  let drills = cam_ops::mouse_bite_drills(&request).expect("mouse-bite drills compute");
  assert!(
    !drills.is_empty(),
    "mouse-bite tabs must produce perforation drill moves"
  );
  let plunges = drills
    .iter()
    .filter(|movement| matches!(movement, Move::Feed { to } if (to.z.mm() - -6.0).abs() < 1.0e-9))
    .count();
  // The tab's 10 mm span on the declared 0.8 mm / 1.6 mm defaults holds round(10 / 1.6) = 6
  // perforations: exactly the count the defaults produce, not a lower bound (O17, S7).
  assert_eq!(
    plunges, 6,
    "a 10 mm tab span holds round(10 / 1.6) = 6 perforations, got {plunges}"
  );
  for movement in &drills {
    if let Move::Rapid { to } = movement {
      assert!(
        to.z.mm() >= 0.0,
        "drill rapids must stay at or above the surface: {movement:?}"
      );
    }
  }
}

/// Slice a single-pass-per-contour move list at every approach rapid.
fn contour_passes(moves: &[Move]) -> Vec<&[Move]> {
  let mut passes = Vec::new();
  let mut start = None;
  for (index, movement) in moves.iter().enumerate() {
    // The clearance rapid is part of its approach, not a new pass.
    if matches!(movement, Move::Rapid { to } if (to.z.mm() - cam_model::DEFAULT_SAFE_Z_MM).abs() < 1.0e-9)
    {
      if let Some(from) = start {
        passes.push(&moves[from..index]);
      }
      start = Some(index);
    }
  }
  if let Some(from) = start {
    passes.push(&moves[from..]);
  }
  passes
}

#[test]
fn cutout_cuts_multiple_disjoint_contours_in_sequence() {
  let job = Job::default_sheet();
  let first = rectangle(100.0, 50.0);
  let second = shifted_rectangle(120.0, 0.0, 20.0, 10.0);
  let params = cutout_params(0.0, 2.0, 2.0, Vec::new(), TabKind::Straight);
  let moves = cutout(&CutoutRequest {
    contours: &[first, second],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  // Each contour produces its own pass cycle (one plunge at -2 mm).
  assert_eq!(plunge_depths(&moves), vec![-2.0, -2.0]);
}

#[test]
fn cutout_offset_collapse_names_the_tool_radius_and_margin() {
  let job = Job::default_sheet();
  let contour = notched_contour(2.0);
  let params = cutout_params(0.0, 2.0, 2.0, Vec::new(), TabKind::Straight);
  let error = cutout(&CutoutRequest {
    contours: &[contour],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect_err("a 2 mm concave notch cannot take a 3 mm tool radius");
  assert_eq!(
    error.to_string(),
    "the tool does not fit: offset collapsed the contour: an arc radius would collapse \
     (offset by tool radius + margin: margin 0 mm, tool Ø6 mm)"
  );
}

#[test]
fn cutout_skips_interior_contours_when_cut_interiors_is_false() {
  let job = Job::default_sheet();
  let outer = rectangle(100.0, 50.0);
  let inner = shifted_rectangle(40.0, 20.0, 20.0, 10.0);
  let params = cutout_params(0.0, 2.0, 2.0, Vec::new(), TabKind::Straight);
  let moves = cutout(&CutoutRequest {
    contours: &[outer, inner],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  assert_eq!(plunge_depths(&moves), vec![-2.0]);
  // Only the outside offset of the board outline is cut.
  let (min_x, min_y, max_x, max_y) = bounds_of(&cutting_points(&moves, -2.0));
  assert!((min_x + 3.0).abs() < 1.0e-6, "min_x {min_x}");
  assert!((min_y + 3.0).abs() < 1.0e-6, "min_y {min_y}");
  assert!((max_x - 103.0).abs() < 1.0e-6, "max_x {max_x}");
  assert!((max_y - 53.0).abs() < 1.0e-6, "max_y {max_y}");
}

#[test]
fn cutout_cuts_interior_contours_to_the_inside_when_cut_interiors_is_true() {
  let job = Job::default_sheet();
  let outer = rectangle(100.0, 50.0);
  let inner = shifted_rectangle(40.0, 20.0, 20.0, 10.0);
  let mut params = cutout_params(0.0, 2.0, 2.0, Vec::new(), TabKind::Straight);
  params.cut_interiors = true;
  let moves = cutout(&CutoutRequest {
    contours: &[outer, inner],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  assert_eq!(plunge_depths(&moves), vec![-2.0, -2.0]);
  let passes = contour_passes(&moves);
  assert_eq!(passes.len(), 2, "one pass cycle per contour");
  // The board outline is still cut outside by the tool radius.
  let (min_x, min_y, max_x, max_y) = bounds_of(&cutting_points(passes[0], -2.0));
  assert!((min_x + 3.0).abs() < 1.0e-6, "outer min_x {min_x}");
  assert!((min_y + 3.0).abs() < 1.0e-6, "outer min_y {min_y}");
  assert!((max_x - 103.0).abs() < 1.0e-6, "outer max_x {max_x}");
  assert!((max_y - 53.0).abs() < 1.0e-6, "outer max_y {max_y}");
  // The interior hole is offset to the INSIDE: the tool centre stays 3 mm inside its edges.
  let (min_x, min_y, max_x, max_y) = bounds_of(&cutting_points(passes[1], -2.0));
  assert!((min_x - 43.0).abs() < 1.0e-6, "inner min_x {min_x}");
  assert!((min_y - 23.0).abs() < 1.0e-6, "inner min_y {min_y}");
  assert!((max_x - 57.0).abs() < 1.0e-6, "inner max_x {max_x}");
  assert!((max_y - 27.0).abs() < 1.0e-6, "inner max_y {max_y}");
}

#[test]
fn a_single_contour_cutout_is_unaffected_by_cut_interiors() {
  let job = small_board();
  let outline = job.outline();
  let mut params = cutout_params(0.0, 2.0, 2.0, Vec::new(), TabKind::Straight);
  let contours = [outline];
  let cutting_tool = tool();
  let safe_z = cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM);
  let plain = cutout(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &cutting_tool,
    job: &job,
    safe_z,
  })
  .expect("cutout computes");
  params.cut_interiors = true;
  let with_interiors = cutout(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &cutting_tool,
    job: &job,
    safe_z,
  })
  .expect("cutout computes");
  assert_eq!(with_interiors, plain);
}

#[test]
fn mouse_bite_drills_follow_cut_interiors() {
  let job = small_board();
  let outer = rectangle(100.0, 50.0);
  let inner = shifted_rectangle(40.0, 20.0, 20.0, 10.0);
  let contours = [outer, inner];
  let cutting_tool = tool();
  let safe_z = cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM);
  let mut params = cutout_params(
    0.0,
    job.thickness.mm(),
    0.8,
    vec![Tab {
      position: 0.25,
      width: Length::from_mm(8.0),
      height: Length::from_mm(0.6),
    }],
    TabKind::MouseBites,
  );
  let holes = |moves: &[Move]| {
    moves
      .iter()
      .filter(|movement| {
        matches!(movement, Move::Feed { to } if (to.z.mm() + job.thickness.mm()).abs() < 1.0e-9)
      })
      .count()
  };
  let plain = cam_ops::mouse_bite_drills(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &cutting_tool,
    job: &job,
    safe_z,
  })
  .expect("drills compute");
  let plain_holes = holes(&plain);
  assert_eq!(plain_holes, 5, "only the outline's tab span is perforated");
  params.cut_interiors = true;
  let with_interiors = cam_ops::mouse_bite_drills(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &cutting_tool,
    job: &job,
    safe_z,
  })
  .expect("drills compute");
  assert_eq!(
    holes(&with_interiors),
    2 * plain_holes,
    "the interior contour's tab span is perforated too"
  );
}

#[test]
fn cutout_with_tabs_simulates_without_collision() {
  let job = Job::default_sheet();
  let outline = job.outline();
  let params = cutout_params(
    0.0,
    job.thickness.mm(),
    0.8,
    vec![
      Tab {
        position: 0.1,
        width: Length::from_mm(6.0),
        height: Length::from_mm(0.6),
      },
      Tab {
        position: 0.6,
        width: Length::from_mm(6.0),
        height: Length::from_mm(0.6),
      },
    ],
    TabKind::Straight,
  );
  let moves = cutout(&CutoutRequest {
    contours: &[outline],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");

  let stream = cam_move::MoveStream {
    segments: vec![cam_move::Segment {
      name: "cutout".to_owned(),
      tool_number: 1,
      tool: cam_move::ToolShape::cylinder(tool().diameter),
      feed_rate: 100.0,
      plunge_rate: 30.0,
      spindle_speed: 18_000,
      moves,
    }],
    safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
    home: cam_geom::Point2::new(0.0, 0.0),
  };

  let mut field = cam_sim::Heightfield::new(&job, Length::from_mm(1.0)).expect("field fits");
  let removal = cam_sim::sweep::apply(&stream, &mut field);
  assert!(
    removal.crashes.is_empty(),
    "a cutout with tabs must not rapid into the stock: {:?}",
    removal.crashes
  );
  assert!(
    removal.moves > 0,
    "the simulation must walk the cutout moves"
  );
}

#[test]
fn cutout_with_mouse_bite_tabs_simulates_without_collision() {
  let job = Job::default_sheet();
  let outline = job.outline();
  let params = cutout_params(
    0.0,
    job.thickness.mm(),
    0.8,
    vec![Tab {
      position: 0.25,
      width: Length::from_mm(8.0),
      height: Length::from_mm(0.6),
    }],
    TabKind::MouseBites,
  );
  let request = CutoutRequest {
    contours: &[outline],
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: cam_units::Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  };
  let moves = cutout(&request).expect("cutout computes");
  let drills = cam_ops::mouse_bite_drills(&request).expect("mouse-bite drills compute");

  let stream = cam_move::MoveStream {
    segments: vec![
      cam_move::Segment {
        name: "mouse-bites".to_owned(),
        tool_number: 101,
        tool: cam_move::ToolShape::cylinder(params.mouse_bite_diameter),
        feed_rate: 100.0,
        plunge_rate: 30.0,
        spindle_speed: 18_000,
        moves: drills,
      },
      cam_move::Segment {
        name: "cutout".to_owned(),
        tool_number: 1,
        tool: cam_move::ToolShape::cylinder(tool().diameter),
        feed_rate: 100.0,
        plunge_rate: 30.0,
        spindle_speed: 18_000,
        moves,
      },
    ],
    safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
    home: cam_geom::Point2::new(0.0, 0.0),
  };

  let mut field = cam_sim::Heightfield::new(&job, Length::from_mm(1.0)).expect("field fits");
  let removal = cam_sim::sweep::apply(&stream, &mut field);
  assert!(
    removal.crashes.is_empty(),
    "a mouse-bite tab cutout with perforation drills must not rapid into the stock: {:?}",
    removal.crashes
  );
}

#[test]
fn cutout_with_extracut_length_extends_the_first_cut_over_the_closing_point() {
  let job = small_board();
  let outline = job.outline();
  let mut params = cutout_params(0.0, 2.0, 2.0, Vec::new(), TabKind::Straight);
  let contours = [outline];
  let plain = cutout(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");
  params.extracut_length = Length::from_mm(0.1);
  let extended = cutout(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("cutout computes");

  // The first cut now begins 0.1 mm before the closing point, so one lead move is added in front
  // of the plain walk — one per pass, and never one lost (O17, S6).
  assert_eq!(
    extended.len(),
    plain.len() + 1,
    "the extracut adds the lead move, one per pass: {} plain, {} extended",
    plain.len(),
    extended.len()
  );
  // The lead move ends on the closing point, which the plain walk's last move ends on too: the
  // point where the cut meets its own start still exists in the program.
  let closing = plain
    .last()
    .map(|movement| movement.destination())
    .expect("the plain walk ends");
  let lead_to = extended[3].destination();
  assert!(
    (lead_to.z.mm() - -2.0).abs() < 1.0e-9,
    "the lead cuts at depth: {:?}",
    extended[3]
  );
  assert!(
    (lead_to.x.mm() - closing.x.mm()).abs() < 1.0e-9
      && (lead_to.y.mm() - closing.y.mm()).abs() < 1.0e-9,
    "the lead ends on the closing point: {:?} vs {closing:?}",
    extended[3]
  );
  // And it starts 0.1 mm before it: the plunge that opens the pass sits that far back.
  let origin = extended[2].destination();
  let distance = origin.xy().distance_to(closing.xy());
  assert!(
    (distance - 0.1).abs() < 1.0e-6,
    "the pass starts 0.1 mm before the closing point: {origin:?} vs {closing:?}"
  );
  // Everything after the lead is the plain walk, move for move: the extracut only leads the cut.
  assert_eq!(
    &extended[4..],
    &plain[3..],
    "the contour walk is untouched behind the lead"
  );
}

/// Every feed in a drill triplet list is one perforation's plunge: each hole is a rapid, a plunge
/// and a retract, so the feeds count the holes.
fn feed_moves(moves: &[Move]) -> usize {
  moves
    .iter()
    .filter(|movement| matches!(movement, Move::Feed { .. }))
    .count()
}

#[test]
fn mouse_bite_holes_follow_the_declared_diameter_and_pitch() {
  let job = small_board();
  let outline = job.outline();
  let mut params = cutout_params(
    0.0,
    1.6,
    1.6,
    vec![Tab {
      position: 0.25,
      width: Length::from_mm(10.0),
      height: Length::from_mm(0.6),
    }],
    TabKind::MouseBites,
  );
  // The declared numbers here are the defaults: a 10 mm span holds round(10 / 1.6) = 6 holes, so
  // an old document that declares nothing new is unchanged (O17, S7).
  let contours = [outline];
  let default_drills = cam_ops::mouse_bite_drills(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("mouse-bite drills compute");
  assert_eq!(
    feed_moves(&default_drills),
    6,
    "a 10 mm span on the 0.8 mm / 1.6 mm defaults holds six perforations"
  );
  // The criterion's numbers: a 0.4 mm hole on a 1.0 mm pitch is exactly
  // max(2, round(span / 1.0)) holes in the span (O17, S7).
  params.mouse_bite_diameter = Length::from_mm(0.4);
  params.mouse_bite_pitch = Length::from_mm(1.0);
  let drills = cam_ops::mouse_bite_drills(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect("mouse-bite drills compute");
  assert_eq!(
    feed_moves(&drills),
    10,
    "a 10 mm span on a 1.0 mm pitch holds exactly max(2, round(10 / 1.0)) = 10 perforations"
  );
}

#[test]
fn mouse_bite_drills_refuse_a_pitch_that_asks_for_too_many_holes() {
  let job = small_board();
  let outline = job.outline();
  let mut params = cutout_params(
    0.0,
    1.6,
    1.6,
    vec![Tab {
      position: 0.25,
      width: Length::from_mm(10.0),
      height: Length::from_mm(0.6),
    }],
    TabKind::MouseBites,
  );
  // A pitch this small on the job's outline would ask for millions of perforations; the drills are
  // refused by name, the same way an invalid diameter or pitch is (O17, S7).
  params.mouse_bite_pitch = Length::from_mm(1.0e-6);
  let contours = [outline];
  let error = cam_ops::mouse_bite_drills(&CutoutRequest {
    contours: &contours,
    params: &params,
    tool: &tool(),
    job: &job,
    safe_z: Length::from_mm(cam_model::DEFAULT_SAFE_Z_MM),
  })
  .expect_err("a pitch below the hole-count bound must refuse");
  assert!(
    matches!(error, ToolpathError::MouseBiteTooManyHoles { .. }),
    "{error:?}"
  );
}
