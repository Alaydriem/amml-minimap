use minimap_core::config::{Config, ConfigClamp, PlayersConfig};

#[test]
fn a_head_size_out_of_range_or_not_finite_is_put_in_range() {
    let clamped = |head_scale| {
        let mut input = Config::default();
        input.players.head_scale = head_scale;
        ConfigClamp::apply(input).players.head_scale
    };
    assert_eq!(clamped(1.5), 1.5);
    for low in [0.0, 0.1, -2.0] {
        assert_eq!(clamped(low), PlayersConfig::MIN_HEAD_SCALE, "{low}");
    }
    assert_eq!(clamped(40.0), PlayersConfig::MAX_HEAD_SCALE);
    // a value that is not a number has no nearest limit, so the default is used
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(clamped(bad), 0.75, "{bad}");
    }
}

#[test]
fn the_default_head_size_is_three_quarters() {
    assert_eq!(PlayersConfig::default().head_scale, 0.75);
}
