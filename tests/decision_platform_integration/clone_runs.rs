//! Clones of a run, as they are and with a new input, options or queuing.

use fico_sdk::decision::platform::RunCloneParams;
use fico_sdk::decision::{RunConfiguration, RunQueuing};
use serde_json::Value;

use crate::runs::Runs;
use crate::suite::{Suite, ended, join_all};

pub async fn run(suite: &Suite, runs: &Runs) {
    let platform = &suite.platform;
    let workspace_id = &suite.workspace_id;
    let original = &runs.first;
    let other_input = suite.other_input();

    // We can clone a run as it is, with a new input, with other options and
    // with queuing disabled, and get back the new runs' IDs. The queuing
    // settings hold only on premium execution classes, and the suite's is
    // standard: the platform may still queue the clone that disables
    // queuing, which the suite does not check, and may ignore a queuing
    // priority, so the suite makes no clone with one.
    let clones = [
        RunCloneParams::default(),
        other_input.clone_with(),
        RunCloneParams {
            options: suite.options(),
            ..Default::default()
        },
        RunCloneParams {
            configuration: Some(RunConfiguration {
                queuing: Some(RunQueuing {
                    disabled: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        },
    ];
    let mut run_ids = Vec::new();
    for params in clones {
        let created = platform
            .clone_run(workspace_id, original, params)
            .await
            .unwrap();
        assert_ne!(&created.run_id, original);
        run_ids.push(created.run_id);
    }
    let [as_is, new_input, options, disabled] = <[String; 4]>::try_from(run_ids).unwrap();
    suite.log(&format!(
        "clone_runs: as is {as_is}, new input {new_input}, options {options}, \
         queuing disabled {disabled}"
    ));

    // The cloned run is discoverable.
    platform
        .get_run_information(workspace_id, &as_is)
        .await
        .unwrap();

    // The clones run to the end.
    let results =
        join_all([&as_is, &new_input, &options, &disabled].map(|run_id| suite.wait(run_id))).await;
    for (result, _) in &results {
        let status = result.information.metadata.status;
        assert!(ended(status), "{} is {status:?}", result.information.id);
    }

    // The clone keeps the input, or takes the new one.
    suite.assert_input(&as_is, &suite.input()).await;
    suite.assert_input(&new_input, &other_input).await;

    // The clone takes the new options.
    let (name, value) = suite.option();
    let information = &results[2].0.information;
    let request_options = information.metadata.options.as_ref();
    let request_options = request_options.and_then(|o| o.request_options.as_ref());
    let option = request_options.and_then(|o| o.get(name));
    assert_eq!(option, Some(&Value::String(value.to_owned())));
}
