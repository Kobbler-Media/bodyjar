//! `AppsDatabase.getAppAttributes`: what the title's BDJO says about each application.

use std::sync::{Mutex, PoisonError};

use bdj_disc::bdmv::BdjoApp;
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::list::{new_array, new_int_array};
use crate::natutil;

const ENTRY: &str = "org/dvb/application/DiscApplication";

/// The application table of the running title.
#[derive(Default)]
pub struct AppTable(Mutex<Vec<BdjoApp>>);

impl AppTable {
    pub fn publish(&self, apps: Vec<BdjoApp>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = apps;
    }

    pub fn entry(&self, oid: i32, aid: i32) -> Option<BdjoApp> {
        let apps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        apps.iter().find(|a| (a.org_id as i32, i32::from(a.app_id)) == (oid, aid)).cloned()
    }
}

/// The attributes of an application, or null when the title's table does not list it.
pub fn attributes_of(
    c: &mut NativeCtx<'_>,
    table: &AppTable,
    id: JRef,
) -> Result<JRef, JavaFault> {
    let oid = natutil::fget_i32(c.machine(), id, "oid")?;
    let aid = natutil::fget_i32(c.machine(), id, "aid")?;
    let Some(app) = table.entry(oid, aid) else { return Ok(JRef::NULL) };
    let mut names = Vec::new();
    for text in app.names.iter().flat_map(|n| [&n.lang, &n.name]) {
        names.push(c.new_string(text)?);
    }
    let profiles: Vec<i32> = app
        .profiles
        .iter()
        .flat_map(|p| {
            [p.profile_number.into(), p.major_version.into(), p.minor_version.into(), p.micro_version.into()]
        })
        .collect();
    let names = new_array(c.machine(), "java/lang/String", &names)?;
    let profiles = new_int_array(c.machine(), &profiles)?;
    let icon = c.new_string(&app.icon_locator)?;
    let base = c.new_string(&app.base_dir)?;
    let extension = c.new_string(&app.classpath_extension)?;
    let entry = natutil::alloc(c.machine(), ENTRY)?;
    natutil::call_void(
        c,
        entry,
        "<init>",
        "(Lorg/dvb/application/AppID;IIIII[Ljava/lang/String;[ILjava/lang/String;ILjava/lang/String;Ljava/lang/String;)V",
        &[
            Value::Ref(id),
            Value::Int(app.control_code.into()),
            Value::Int(app.app_type.into()),
            Value::Int(app.priority.into()),
            Value::Int(app.binding.into()),
            Value::Int(app.visibility.into()),
            Value::Ref(names),
            Value::Ref(profiles),
            Value::Ref(icon),
            Value::Int(app.icon_flags.into()),
            Value::Ref(base),
            Value::Ref(extension),
        ],
    )?;
    Ok(entry)
}
