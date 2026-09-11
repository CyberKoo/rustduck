#[test]
fn facade_reexports_the_safe_core() {
    let _ = rustduck::TS_PACKET_SIZE;
    let _: rustduck::Result<()> = Ok(());
}

#[cfg(feature = "ext-transport-stream")]
#[test]
fn facade_exposes_the_transport_stream_extension_only_when_enabled() {
    assert_eq!(rustduck::ext::transport_stream::TS_PACKET_SIZE, 188);
}

#[cfg(feature = "ext-resync")]
#[test]
fn resync_feature_enables_the_transport_stream_extension_and_resync_namespace() {
    let config = rustduck::ext::resync::ResyncConfig::default();
    let _ = rustduck::ext::resync::ResyncDecoder::new(config);
    assert_eq!(rustduck::ext::transport_stream::TS_PACKET_SIZE, 188);
}
