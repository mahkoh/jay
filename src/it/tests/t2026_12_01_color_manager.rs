use crate::cmm::cmm_render_intent::RenderIntent;
use crate::globals::GlobalBase;
use crate::ifs::color_management::*;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_image_description_info::TestLuminances;
use crate::it::test_ifs::test_image_description_info::TestTargetLuminance;
use crate::it::testrun::TestRun;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let srgb_gamma22_id = run.state.color_manager.srgb_gamma22().id.raw();
    let windows_scrgb_id = run.state.color_manager.windows_scrgb().id.raw();
    let windows_bt2100_id = run.state.color_manager.windows_bt2100().id.raw();

    let client = run.create_client()?;
    let cm = client.get_color_manager();
    client.sync().await;

    let caps = cm.capabilities()?;
    let sorted = |mut v: Vec<u32>| {
        v.sort();
        v
    };
    tassert_eq!(
        sorted(caps.intents.clone()),
        sorted(vec![
            RENDER_INTENT_PERCEPTUAL,
            RENDER_INTENT_RELATIVE,
            RENDER_INTENT_RELATIVE_BPC,
            RENDER_INTENT_ABSOLUTE_NO_ADAPTATION,
        ]),
    );
    tassert_eq!(
        sorted(caps.features.clone()),
        sorted(vec![
            FEATURE_PARAMETRIC,
            FEATURE_SET_PRIMARIES,
            FEATURE_SET_TF_POWER,
            FEATURE_SET_LUMINANCES,
            FEATURE_SET_MASTERING_DISPLAY_PRIMARIES,
            FEATURE_EXTENDED_TARGET_VOLUME,
            FEATURE_WINDOWS_SCRGB,
            FEATURE_WINDOWS_BT2100,
        ]),
    );
    tassert_eq!(
        sorted(caps.tfs.clone()),
        sorted(vec![
            TRANSFER_FUNCTION_BT1886,
            TRANSFER_FUNCTION_GAMMA22,
            TRANSFER_FUNCTION_GAMMA28,
            TRANSFER_FUNCTION_ST240,
            TRANSFER_FUNCTION_EXT_LINEAR,
            TRANSFER_FUNCTION_LOG_100,
            TRANSFER_FUNCTION_LOG_316,
            TRANSFER_FUNCTION_ST2084_PQ,
            TRANSFER_FUNCTION_ST428,
            TRANSFER_FUNCTION_COMPOUND_POWER_2_4,
        ]),
    );
    tassert_eq!(
        sorted(caps.primaries.clone()),
        sorted(vec![
            PRIMARIES_SRGB,
            PRIMARIES_PAL_M,
            PRIMARIES_PAL,
            PRIMARIES_NTSC,
            PRIMARIES_GENERIC_FILM,
            PRIMARIES_BT2020,
            PRIMARIES_CIE1931_XYZ,
            PRIMARIES_DCI_P3,
            PRIMARIES_DISPLAY_P3,
            PRIMARIES_ADOBE_RGB,
        ]),
    );

    let scrgb = cm.create_windows_scrgb();
    let bt2100 = cm.create_windows_bt2100();
    client.sync().await;
    tassert_eq!(scrgb.identity()?, windows_scrgb_id);
    tassert_eq!(bt2100.identity()?, windows_bt2100_id);

    let scrgb_info = scrgb.get_information();
    let bt2100_info = bt2100.get_information();
    client.sync().await;
    let scrgb_info = scrgb_info.info()?;
    let bt2100_info = bt2100_info.info()?;
    tassert_eq!(scrgb_info.tf_named, Some(TRANSFER_FUNCTION_EXT_LINEAR));
    tassert_eq!(scrgb_info.primaries_named, Some(PRIMARIES_SRGB));
    tassert_eq!(
        scrgb_info.luminances,
        Some(TestLuminances {
            min_lum: 0,
            max_lum: 80,
            reference_lum: 203,
        }),
    );
    tassert_eq!(scrgb_info.target_primaries, bt2100_info.primaries);
    tassert_eq!(
        scrgb_info.target_luminance,
        Some(TestTargetLuminance {
            min_lum: 0,
            max_lum: 10000,
        }),
    );
    tassert_eq!(bt2100_info.tf_named, Some(TRANSFER_FUNCTION_ST2084_PQ));
    tassert_eq!(bt2100_info.primaries_named, Some(PRIMARIES_BT2020));
    tassert_eq!(
        bt2100_info.luminances,
        Some(TestLuminances {
            min_lum: 0,
            max_lum: 10000,
            reference_lum: 203,
        }),
    );

    let creator = cm.create_parametric_creator();
    creator.set_tf_named(TRANSFER_FUNCTION_GAMMA22);
    creator.set_primaries_named(PRIMARIES_SRGB);
    let srgb = creator.create();
    let creator = cm.create_parametric_creator();
    creator.set_tf_named(TRANSFER_FUNCTION_ST2084_PQ);
    creator.set_primaries_named(PRIMARIES_BT2020);
    let pq = creator.create();
    let creator = cm.create_parametric_creator();
    creator.set_tf_named(TRANSFER_FUNCTION_GAMMA22);
    creator.set_primaries_named(PRIMARIES_DISPLAY_P3);
    creator.set_luminances(0, 400, 200);
    let p3 = creator.create();
    client.sync().await;
    tassert_eq!(srgb.identity()?, srgb_gamma22_id);
    tassert_eq!(pq.identity()?, windows_bt2100_id);
    let p3_id = p3.identity()?;
    tassert_ne!(p3_id, srgb_gamma22_id);
    tassert_ne!(p3_id, windows_scrgb_id);
    tassert_ne!(p3_id, windows_bt2100_id);

    let p3_info = p3.get_information();
    client.sync().await;
    let p3_info = p3_info.info()?;
    tassert_eq!(p3_info.tf_named, Some(TRANSFER_FUNCTION_GAMMA22));
    tassert_eq!(p3_info.primaries_named, Some(PRIMARIES_DISPLAY_P3));
    tassert_eq!(
        p3_info.luminances,
        Some(TestLuminances {
            min_lum: 0,
            max_lum: 400,
            reference_lum: 200,
        }),
    );
    tassert_eq!(
        p3_info.target_luminance,
        Some(TestTargetLuminance {
            min_lum: 0,
            max_lum: 400,
        }),
    );
    tassert_eq!(p3_info.target_primaries, p3_info.primaries);

    let win = client.create_window().await?;
    win.map2().await?;
    let surface = &win.surface.surface;
    let server = &surface.server;
    tassert_eq!(server.color_description().id.raw(), srgb_gamma22_id);

    let cms = cm.get_surface(surface);
    cms.set_image_description(&scrgb, RENDER_INTENT_RELATIVE);
    client.sync().await;
    tassert_eq!(server.color_description().id.raw(), srgb_gamma22_id);
    surface.commit();
    client.sync().await;
    tassert_eq!(server.color_description().id.raw(), windows_scrgb_id);
    tassert_eq!(server.render_intent(), RenderIntent::Relative);

    cms.set_image_description(&p3, RENDER_INTENT_ABSOLUTE_NO_ADAPTATION);
    surface.commit();
    client.sync().await;
    tassert_eq!(server.color_description().id.raw(), p3_id);
    tassert_eq!(server.render_intent(), RenderIntent::AbsoluteNoAdaptation);

    cms.unset_image_description();
    surface.commit();
    client.sync().await;
    tassert_eq!(server.color_description().id.raw(), srgb_gamma22_id);
    tassert_eq!(server.render_intent(), RenderIntent::Perceptual);

    cms.set_image_description(&bt2100, RENDER_INTENT_RELATIVE_BPC);
    surface.commit();
    client.sync().await;
    tassert_eq!(server.color_description().id.raw(), windows_bt2100_id);
    tassert_eq!(server.render_intent(), RenderIntent::RelativeBpc);

    cms.destroy();
    client.sync().await;
    tassert_eq!(server.color_description().id.raw(), windows_bt2100_id);
    surface.commit();
    client.sync().await;
    tassert_eq!(server.color_description().id.raw(), srgb_gamma22_id);
    tassert_eq!(server.render_intent(), RenderIntent::Perceptual);

    let cms = cm.get_surface(surface);
    cms.set_image_description(&scrgb, RENDER_INTENT_PERCEPTUAL);
    surface.commit();
    client.sync().await;
    tassert_eq!(server.color_description().id.raw(), windows_scrgb_id);

    let output_cd_id = ds.output.node_state[LiveTL]
        .color_description
        .get()
        .id
        .raw();

    let fb = cm.get_surface_feedback(surface);
    let preferred_changed = fb.preferred_changed.expect()?;
    let preferred = fb.get_preferred();
    let preferred_parametric = fb.get_preferred_parametric();
    let wl_output: WlOutputId = client.bind_global(ds.output.global.name(), WlOutput, 4);
    let cmo = cm.get_output(wl_output);
    let image_description_changed = cmo.image_description_changed.expect()?;
    let output_desc = cmo.get_image_description();
    client.sync().await;
    tassert_eq!(preferred.identity()?, output_cd_id);
    tassert_eq!(preferred_parametric.identity()?, output_cd_id);
    tassert_eq!(output_desc.identity()?, output_cd_id);
    preferred_changed.none()?;
    image_description_changed.none()?;

    run.cfg.set_brightness(&ds.output, Some(160.0))?;
    client.sync().await;
    let new_output_cd_id = ds.output.node_state[LiveTL]
        .color_description
        .get()
        .id
        .raw();
    tassert_ne!(new_output_cd_id, output_cd_id);
    tassert_eq!(preferred_changed.next()?, new_output_cd_id);
    preferred_changed.none()?;
    image_description_changed.next()?;
    image_description_changed.none()?;

    let preferred = fb.get_preferred();
    let output_desc = cmo.get_image_description();
    client.sync().await;
    tassert_eq!(preferred.identity()?, new_output_cd_id);
    tassert_eq!(output_desc.identity()?, new_output_cd_id);
    let output_info = output_desc.get_information();
    client.sync().await;
    let output_info = output_info.info()?;
    tassert_eq!(output_info.tf_named, Some(TRANSFER_FUNCTION_GAMMA22));
    tassert_eq!(output_info.primaries_named, Some(PRIMARIES_SRGB));
    tassert_eq!(output_info.luminances.map(|l| l.reference_lum), Some(160));
    tassert_eq!(server.color_description().id.raw(), windows_scrgb_id);

    fb.destroy();
    cmo.destroy();
    cms.destroy();
    for desc in [scrgb, bt2100, srgb, pq, p3, preferred, output_desc] {
        desc.destroy();
    }
    client.sync().await;

    Ok(())
}
