//! Instance operations.

use fico_sdk::decision::platform::{
    InstanceCreateParams, InstanceUpdateParams, WorkspaceUpdateParams,
};

use crate::suite::Suite;

/// The two instances that the later stages use, on the same build.
pub struct Instances {
    /// The workspace's default instance, the baseline of experiments.
    pub first: String,
    /// The candidate of experiments.
    pub second: String,
}

pub async fn run(suite: &Suite, build_id: &str) -> Instances {
    let platform = &suite.platform;
    let workspace_id = &suite.workspace_id;
    let update = |params: InstanceUpdateParams, instance_id: String| async move {
        platform
            .update_instance(workspace_id, &instance_id, params)
            .await
            .unwrap()
    };

    // We can create some instances.
    let mut created = Vec::new();
    for _ in 0..3 {
        let instance = platform
            .create_instance(workspace_id, build_id, InstanceCreateParams::default())
            .await
            .unwrap();
        created.push(instance.instance_id);
    }
    let [first, second, third] = <[String; 3]>::try_from(created).unwrap();

    // We can list instances.
    let instances = platform.list_instances(workspace_id).await.unwrap();
    assert!(instances.len() >= 3);
    for instance_id in [&first, &second, &third] {
        assert!(instances.iter().any(|e| &e.instance_id == instance_id));
    }

    // We can get the instance and it exists.
    let instance = platform.get_instance(workspace_id, &first).await.unwrap();
    assert_eq!(instance.instance_id, first);
    assert!(
        platform
            .instance_exists(workspace_id, &first)
            .await
            .unwrap()
    );

    // We can update the instance.
    let name = "Jumping McJumpface";
    let description = "Loves to hop around";
    let params = InstanceUpdateParams {
        name: Some(name.to_owned()),
        description: Some(description.to_owned()),
        ..Default::default()
    };
    let instance = update(params, first.clone()).await;
    assert_eq!(instance.name, name);
    assert_eq!(instance.description, description);

    // We can lock the instance, and unlock it so that the suite can go
    // on.
    let lock = |locked| InstanceUpdateParams {
        locked: Some(locked),
        ..Default::default()
    };
    assert!(update(lock(true), first.clone()).await.locked);
    assert!(!update(lock(false), first.clone()).await.locked);

    // We can delete an instance.
    platform
        .delete_instance(workspace_id, &third)
        .await
        .unwrap();
    assert!(
        !platform
            .instance_exists(workspace_id, &third)
            .await
            .unwrap()
    );

    // We can set the default instance of a workspace.
    let params = WorkspaceUpdateParams {
        default_instance_id: Some(first.clone()),
        ..Default::default()
    };
    platform
        .update_workspace(workspace_id, params)
        .await
        .unwrap();

    Instances { first, second }
}
