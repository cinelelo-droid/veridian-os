//! PM-2 interrupt-routing contract tests.

use crate::platform::{
    CpuTopology, InterruptRouter, InterruptSource, LogicalProcessor, PciBdf, PlatformError, Route,
    Vector,
};

fn topology() -> CpuTopology<4> {
    let mut topology = CpuTopology::new();
    topology
        .add_processor(LogicalProcessor::new(0))
        .expect("processor 0");
    topology
        .add_processor(LogicalProcessor::new(1))
        .expect("processor 1");
    topology
}

fn line(line: u16) -> InterruptSource {
    InterruptSource::LegacyIsaLine { line }
}

#[test]
fn all_interrupt_source_forms_are_typed_and_distinct() {
    let bdf = PciBdf::new(0, 2, 3, 1).expect("valid BDF");
    let sources = [
        line(5),
        InterruptSource::PciMsi { bdf, message: 0 },
        InterruptSource::PciMsiX {
            bdf,
            table_entry: 0,
        },
    ];
    assert_ne!(sources[0], sources[1]);
    assert_ne!(sources[1], sources[2]);
    assert_eq!(bdf.device(), 3);
    assert_eq!(bdf.function(), 1);
}

#[test]
fn invalid_bdf_is_rejected_without_hardware_fields() {
    assert_eq!(PciBdf::new(0, 0, 32, 0), Err(PlatformError::InvalidPciBdf));
    assert_eq!(PciBdf::new(0, 0, 0, 8), Err(PlatformError::InvalidPciBdf));
}

#[test]
fn topology_is_bounded_and_rejects_duplicate_processors() {
    let mut topology: CpuTopology<1> = CpuTopology::new();
    let cpu = LogicalProcessor::new(7);
    topology.add_processor(cpu).expect("first processor");
    assert_eq!(topology.processor_count(), 1);
    assert!(topology.contains(cpu));
    assert_eq!(
        topology.add_processor(cpu),
        Err(PlatformError::DuplicateProcessor)
    );
    assert_eq!(
        topology.add_processor(LogicalProcessor::new(8)),
        Err(PlatformError::ProcessorCapacityExceeded)
    );
}

#[test]
fn invalid_processor_is_rejected_transactionally() {
    let topology = topology();
    let mut router: InterruptRouter<4> = InterruptRouter::new();
    let route = Route::new(line(1), LogicalProcessor::new(99), Vector::new(32));
    assert_eq!(
        router.add_route(&topology, route),
        Err(PlatformError::InvalidProcessor)
    );
    assert_eq!(router.route_count(), 0);
    assert_eq!(router.resolve_route(route.source()), None);
}

#[test]
fn vector_collision_is_scoped_to_one_processor() {
    let topology = topology();
    let mut router: InterruptRouter<4> = InterruptRouter::new();
    let first = Route::new(line(1), LogicalProcessor::new(0), Vector::new(32));
    let collision = Route::new(line(2), LogicalProcessor::new(0), Vector::new(32));
    let other_cpu = Route::new(line(3), LogicalProcessor::new(1), Vector::new(32));

    router.add_route(&topology, first).expect("first route");
    assert_eq!(
        router.add_route(&topology, collision),
        Err(PlatformError::VectorCollision)
    );
    router
        .add_route(&topology, other_cpu)
        .expect("same vector on another processor");
    assert_eq!(router.route_count(), 2);
}

#[test]
fn duplicate_source_is_rejected_even_with_a_new_target() {
    let topology = topology();
    let mut router: InterruptRouter<4> = InterruptRouter::new();
    let source = line(4);
    router
        .add_route(
            &topology,
            Route::new(source, LogicalProcessor::new(0), Vector::new(40)),
        )
        .expect("first route");
    assert_eq!(
        router.add_route(
            &topology,
            Route::new(source, LogicalProcessor::new(1), Vector::new(41)),
        ),
        Err(PlatformError::DuplicateInterruptSource)
    );
    assert_eq!(router.route_count(), 1);
}

#[test]
fn remove_and_resolve_are_deterministic_and_release_the_pair() {
    let topology = topology();
    let mut router: InterruptRouter<2> = InterruptRouter::new();
    let first = Route::new(line(8), LogicalProcessor::new(0), Vector::new(50));
    let replacement = Route::new(line(9), LogicalProcessor::new(0), Vector::new(50));

    router.add_route(&topology, first).expect("first route");
    assert_eq!(router.resolve_route(first.source()), Some(first));
    assert_eq!(router.remove_route(first.source()), Ok(first));
    assert_eq!(
        router.remove_route(first.source()),
        Err(PlatformError::InterruptRouteNotFound)
    );
    router
        .add_route(&topology, replacement)
        .expect("released vector pair");
    assert_eq!(router.route_count(), 1);
}

#[test]
fn route_capacity_is_strict_and_failures_do_not_mutate_count() {
    let topology = topology();
    let mut router: InterruptRouter<1> = InterruptRouter::new();
    router
        .add_route(
            &topology,
            Route::new(line(10), LogicalProcessor::new(0), Vector::new(60)),
        )
        .expect("first route");
    assert_eq!(
        router.add_route(
            &topology,
            Route::new(line(11), LogicalProcessor::new(1), Vector::new(61)),
        ),
        Err(PlatformError::InterruptRouteCapacityExceeded)
    );
    assert_eq!(router.route_count(), 1);
}
