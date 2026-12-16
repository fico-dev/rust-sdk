//! Instance operations, on `v1/applications/{workspace_id}/instances`.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::Platform;
use super::build::BuildRef;
use crate::decision::id::safe_id;
use crate::decision::path::api_path;
use crate::decision::{ContentFormat, Instance, InstanceConfiguration, RunQueuing};
use crate::tool::{InWorkspace, NoParams, Tool};
use crate::{Error, Result};

/// Execution class of the instances that run through an integration.
const INTEGRATION: &str = "integration";

/// The reserved instance ID that names a workspace's default
/// instance.
///
/// A call that runs on an instance, such as [`Platform::create_run`],
/// reads `default` as the workspace's
/// [`default_instance_id`](crate::decision::Workspace::default_instance_id)
/// when it has one. It reads the workspace first, only for this ID. A
/// workspace's first push makes [`LATEST_INSTANCE_ID`] its default, so a
/// workspace without one has usually never been pushed, and has no
/// `latest` yet. Then a run sends no instance, and the platform records
/// it in its reserved `devint`, which needs no push for a tracked run;
/// [`Platform::create_input_set`], which needs an instance that exists,
/// reads `default` as `latest`. No instance can have this ID:
/// [`Platform::create_instance`] rejects it, and so does a workspace's
/// default instance.
pub const DEFAULT_INSTANCE_ID: &str = "default";

/// The instance that the platform makes for every workspace, which runs
/// the build of the workspace's last push.
pub const LATEST_INSTANCE_ID: &str = "latest";

/// Why [`DEFAULT_INSTANCE_ID`] can't be an instance's ID.
const RESERVED: &str = "`default` is reserved: it names the workspace's default instance";

/// [`Error::Invalid`] if `instance_id` is [`DEFAULT_INSTANCE_ID`],
/// which no instance can have.
pub(crate) fn check_not_reserved(instance_id: Option<&str>) -> Result<()> {
    match instance_id {
        Some(DEFAULT_INSTANCE_ID) => Err(Error::Invalid {
            reason: RESERVED.to_owned(),
        }),
        _ => Ok(()),
    }
}

/// Tool arguments that address an instance, plus the operation's parameters.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct InstanceRef<P> {
    /// ID of the workspace.
    pub(crate) workspace_id: String,
    /// ID of the instance.
    pub(crate) instance_id: String,
    #[serde(flatten)]
    pub(crate) params: P,
}

/// Parameters for [`Platform::create_instance`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(default)]
pub struct InstanceCreateParams {
    /// ID of the instance. Generated when not set. Can't be `default`,
    /// which names the workspace's default instance.
    pub instance_id: Option<String>,
    /// Name of the instance. Defaults to its ID.
    pub name: Option<String>,
    /// Description of the instance.
    pub description: Option<String>,
    /// Configuration to run the build with. The platform's defaults apply to
    /// the fields that are not set.
    pub configuration: Option<InstanceConfiguration>,
    /// Whether to return the instance with this ID if it exists, instead of
    /// creating one. Needs `instance_id`.
    pub exist_ok: bool,
}

/// Parameters for [`Platform::update_instance`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(default)]
pub struct InstanceUpdateParams {
    /// New name of the instance.
    pub name: Option<String>,
    /// New description of the instance.
    pub description: Option<String>,
    /// ID of the new build the instance runs.
    pub build_id: Option<String>,
    /// Changes to the instance's configuration. Only the fields that are
    /// set change, and in `queuing`, only its fields that are set. `options`
    /// replaces all the options. An execution class other than `integration`,
    /// or an empty `integration_id`, removes the integration.
    pub configuration: Option<InstanceConfiguration>,
    /// Whether to lock (true) or unlock (false) the instance. A locked
    /// instance can't be updated or deleted. Unset leaves it as it is.
    pub locked: Option<bool>,
}

impl Platform {
    /// `instance_id`, unless it is [`DEFAULT_INSTANCE_ID`]: then the
    /// workspace's default instance, or `None` when it has none, for the
    /// platform's own fallback. Reads the workspace only for that ID.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Platform::get_workspace`].
    pub(crate) async fn resolve_instance(
        &self,
        workspace_id: &str,
        instance_id: &str,
    ) -> Result<Option<String>> {
        if instance_id != DEFAULT_INSTANCE_ID {
            return Ok(Some(instance_id.to_owned()));
        }
        let workspace = self.get_workspace(workspace_id).await?;
        Ok(workspace
            .default_instance_id
            .filter(|instance_id| !instance_id.is_empty()))
    }

    /// Creates an instance that runs a build.
    ///
    /// An unset or empty `instance_id` is generated, and an unset or empty
    /// `name` defaults to the ID. With `exist_ok`, an existing instance
    /// with the same ID is returned instead.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Invalid`], before any request, if `instance_id`
    /// is [`DEFAULT_INSTANCE_ID`], which is reserved, if `exist_ok` is set
    /// without an `instance_id`, or if the configuration is invalid: a
    /// queuing priority outside 1 to 9, an `integration_id` with an execution
    /// class other than `integration`, or an `Unknown` input format.
    ///
    /// Also returns the [errors of every method](Platform#errors).
    pub async fn create_instance(
        &self,
        workspace_id: &str,
        build_id: &str,
        params: InstanceCreateParams,
    ) -> Result<Instance> {
        check_not_reserved(params.instance_id.as_deref())?;
        let configuration = params.configuration.map(checked).transpose()?;
        let instance_id = match params
            .instance_id
            .filter(|instance_id| !instance_id.is_empty())
        {
            Some(instance_id) => instance_id,
            None if params.exist_ok => {
                return Err(Error::Invalid {
                    reason: "`exist_ok` needs an `instance_id`".to_owned(),
                });
            }
            None => safe_id("instance"),
        };
        if params.exist_ok {
            match self.get_instance(workspace_id, &instance_id).await {
                Err(Error::Status { status: 404, .. }) => {}
                found => return found,
            }
        }
        let name = match params.name.filter(|name| !name.is_empty()) {
            Some(name) => name,
            None => instance_id.clone(),
        };
        let mut body = json!({ "id": instance_id, "name": name, "version_id": build_id });
        if let Some(description) = params.description {
            body["description"] = description.into();
        }
        if let Some(configuration) = configuration {
            body["configuration"] = to_json(&configuration)?;
        }
        let path = api_path(&["v1", "applications", workspace_id, "instances"])?;
        self.client.post(path).json(&body).send_json().await
    }

    /// Gets an instance.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Status`] with status 404 if the instance does not
    /// exist, and the [errors of every method](Platform#errors).
    pub async fn get_instance(&self, workspace_id: &str, instance_id: &str) -> Result<Instance> {
        let path = api_path(&["v1", "applications", workspace_id, "instances", instance_id])?;
        self.client.get(path).send_json().await
    }

    /// Checks whether an instance exists.
    ///
    /// Returns `false` when the platform answers `404 Not Found`.
    ///
    /// # Errors
    ///
    /// Returns the [errors of every method](Platform#errors), except a 404,
    /// which is `false`.
    pub async fn instance_exists(&self, workspace_id: &str, instance_id: &str) -> Result<bool> {
        let path = api_path(&["v1", "applications", workspace_id, "instances", instance_id])?;
        match self.client.get(path).send().await {
            Ok(_) => Ok(true),
            Err(Error::Status { status: 404, .. }) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Lists the instances of a workspace.
    ///
    /// # Errors
    ///
    /// Returns the [errors of every method](Platform#errors).
    pub async fn list_instances(&self, workspace_id: &str) -> Result<Vec<Instance>> {
        let path = api_path(&["v1", "applications", workspace_id, "instances"])?;
        self.client.get(path).paginate().collect().await
    }

    /// Updates an instance.
    ///
    /// Fields that `params` leaves unset keep their values, inside the
    /// configuration and its queuing settings too. The platform refuses to
    /// update a locked instance, so `locked: false` unlocks it before the
    /// other changes, and `locked: true` locks it after them.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Invalid`] if `instance_id` is
    /// [`DEFAULT_INSTANCE_ID`], which is reserved, if `params` changes
    /// nothing, or if the configuration is invalid, as in
    /// [`Platform::create_instance`], before any request. Also returns it,
    /// instead of sending the update the
    /// platform would refuse, if the fetched instance is locked and
    /// `locked` is not `false`.
    ///
    /// Also returns the [errors of every method](Platform#errors).
    pub async fn update_instance(
        &self,
        workspace_id: &str,
        instance_id: &str,
        params: InstanceUpdateParams,
    ) -> Result<Instance> {
        check_not_reserved(Some(instance_id))?;
        let InstanceUpdateParams {
            name,
            description,
            build_id,
            configuration,
            locked,
        } = params;
        let configuration = configuration
            .filter(|configuration| !sets_nothing(configuration))
            .map(checked)
            .transpose()?;
        let changes = name.is_some()
            || description.is_some()
            || build_id.is_some()
            || configuration.is_some();
        if !changes {
            return match locked {
                Some(locked) => self.lock_instance(workspace_id, instance_id, locked).await,
                None => Err(Error::Invalid {
                    reason: "the update changes nothing: set at least one field".to_owned(),
                }),
            };
        }
        let path = api_path(&["v1", "applications", workspace_id, "instances", instance_id])?;
        if locked == Some(false) {
            self.lock_instance(workspace_id, instance_id, false).await?;
        }
        // The whole instance goes back, so fields this SDK does not model
        // keep their values too.
        let mut instance: Map<String, Value> = self.client.get(&path).send_json().await?;
        // The platform would refuse the PUT with a 403 that doesn't say why.
        if locked != Some(false) && instance.get("locked") == Some(&Value::Bool(true)) {
            return Err(Error::Invalid {
                reason: "the instance is locked: set `locked` to false to update it".to_owned(),
            });
        }
        if let Some(name) = name {
            instance.insert("name".to_owned(), name.into());
        }
        if let Some(description) = description {
            instance.insert("description".to_owned(), description.into());
        }
        if let Some(build_id) = build_id {
            instance.insert("version_id".to_owned(), build_id.into());
        }
        if let Some(configuration) = configuration {
            merge_configuration(&mut instance, &configuration)?;
        }
        let updated = self.client.put(path).json(&instance).send_json().await?;
        match locked {
            Some(true) => self.lock_instance(workspace_id, instance_id, true).await,
            _ => Ok(updated),
        }
    }

    /// Deletes an instance.
    ///
    /// # Errors
    ///
    /// Returns the [errors of every method](Platform#errors).
    pub async fn delete_instance(&self, workspace_id: &str, instance_id: &str) -> Result<()> {
        let path = api_path(&["v1", "applications", workspace_id, "instances", instance_id])?;
        self.client.delete(path).send().await?;
        Ok(())
    }

    /// Locks or unlocks an instance, and returns it.
    async fn lock_instance(
        &self,
        workspace_id: &str,
        instance_id: &str,
        locked: bool,
    ) -> Result<Instance> {
        let path = api_path(&[
            "v1",
            "applications",
            workspace_id,
            "instances",
            instance_id,
            "lock",
        ])?;
        self.client
            .put(path)
            .json(&json!({ "locked": locked }))
            .send_json()
            .await
    }
}

/// `configuration` after the checks that run before sending one: the input
/// format is known, the queuing priority is 1 to 9, and an integration runs
/// on the `integration` execution class, with only an input format.
fn checked(mut configuration: InstanceConfiguration) -> Result<InstanceConfiguration> {
    if let Some(format) = &configuration.format
        && format.format_input.input_type == ContentFormat::Unknown
    {
        return Err(Error::Invalid {
            reason: "the input `format` must be `json` or `multi-file`".to_owned(),
        });
    }
    let priority = configuration.queuing.as_ref().and_then(|q| q.priority);
    if let Some(priority) = priority.filter(|priority| !(1..=9).contains(priority)) {
        return Err(Error::Invalid {
            reason: format!("the queuing `priority` must be between 1 and 9, not {priority}"),
        });
    }
    if configuration
        .integration_id
        .as_deref()
        .is_some_and(|integration_id| !integration_id.is_empty())
    {
        if !matches!(
            configuration.execution_class.as_deref(),
            None | Some("" | INTEGRATION)
        ) {
            return Err(Error::Invalid {
                reason: format!(
                    "when `integration_id` is set, `execution_class` must be `{INTEGRATION}` or unset"
                ),
            });
        }
        configuration.execution_class = Some(INTEGRATION.to_owned());
        if let Some(format) = &mut configuration.format {
            format.format_output = None;
        }
    }
    Ok(configuration)
}

/// Whether `configuration` sets no field, so it changes nothing.
fn sets_nothing(configuration: &InstanceConfiguration) -> bool {
    let InstanceConfiguration {
        execution_class,
        format,
        options,
        secrets_collection_id,
        queuing,
        integration_id,
    } = configuration;
    execution_class.is_none()
        && format.is_none()
        && options.is_none()
        && secrets_collection_id.is_none()
        && integration_id.is_none()
        && queuing
            .as_ref()
            .is_none_or(|RunQueuing { priority, disabled }| {
                priority.is_none() && disabled.is_none()
            })
}

/// Writes the fields that `changes` sets into the configuration of
/// `instance`, a fetched instance. Each one replaces the stored value,
/// except that `queuing` keeps the stored fields it does not set.
///
/// The platform rejects an `integration_id`, even an empty one, with any
/// execution class but `integration`. So, as [`checked`] moves an
/// instance with an `integration_id` to that class, another class removes
/// the stored `integration_id`, and so does an empty one.
fn merge_configuration(
    instance: &mut Map<String, Value>,
    changes: &InstanceConfiguration,
) -> Result<()> {
    let configuration = instance.entry("configuration").or_insert_with(|| json!({}));
    if !configuration.is_object() {
        *configuration = json!({});
    }
    let (Value::Object(stored), Value::Object(changes)) = (configuration, to_json(changes)?) else {
        return Ok(());
    };
    let class = changes.get("execution_class").and_then(Value::as_str);
    if !changes.contains_key("integration_id")
        && class.is_some_and(|class| !class.is_empty() && class != INTEGRATION)
    {
        stored.remove("integration_id");
    }
    for (key, value) in changes {
        match (key.as_str(), value) {
            ("integration_id", Value::String(integration_id)) if integration_id.is_empty() => {
                stored.remove("integration_id");
            }
            ("queuing", Value::Object(fields)) => match stored.get_mut("queuing") {
                Some(Value::Object(queuing)) => queuing.extend(fields),
                _ => {
                    stored.insert(key, Value::Object(fields));
                }
            },
            (_, value) => {
                stored.insert(key, value);
            }
        }
    }
    Ok(())
}

/// `configuration` as the JSON object the API reads, without the fields it
/// does not set.
fn to_json(configuration: &InstanceConfiguration) -> Result<Value> {
    serde_json::to_value(configuration).map_err(|error| Error::Encode {
        reason: "the instance configuration is not serializable".to_owned(),
        source: Some(Box::new(error)),
    })
}

pub(crate) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "decision_platform_instance_create",
            "Creates an instance that runs a build.",
            |cx, a: BuildRef<InstanceCreateParams>| async move {
                cx.platform()?
                    .create_instance(&a.workspace_id, &a.build_id, a.params)
                    .await
            },
        ),
        Tool::new(
            "decision_platform_instance_get",
            "Gets an instance.",
            |cx, a: InstanceRef<NoParams>| async move {
                cx.platform()?
                    .get_instance(&a.workspace_id, &a.instance_id)
                    .await
            },
        )
        .read_only(),
        Tool::new(
            "decision_platform_instance_exists",
            "Checks whether an instance exists.",
            |cx, a: InstanceRef<NoParams>| async move {
                cx.platform()?
                    .instance_exists(&a.workspace_id, &a.instance_id)
                    .await
            },
        )
        .read_only(),
        Tool::new(
            "decision_platform_instance_list",
            "Lists the instances of a workspace.",
            |cx, a: InWorkspace<NoParams>| async move {
                cx.platform()?.list_instances(&a.workspace_id).await
            },
        )
        .read_only(),
        Tool::new(
            "decision_platform_instance_update",
            "Updates an instance.",
            |cx, a: InstanceRef<InstanceUpdateParams>| async move {
                cx.platform()?
                    .update_instance(&a.workspace_id, &a.instance_id, a.params)
                    .await
            },
        )
        .destructive(),
        Tool::new(
            "decision_platform_instance_delete",
            "Deletes an instance.",
            |cx, a: InstanceRef<NoParams>| async move {
                cx.platform()?
                    .delete_instance(&a.workspace_id, &a.instance_id)
                    .await
            },
        )
        .destructive(),
    ]
}
