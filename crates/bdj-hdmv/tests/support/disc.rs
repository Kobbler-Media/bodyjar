use bdj_disc::bdmv::{
    BdjRef, HdmvCommand, HdmvRef, IndexFile, IndexTitle, MovieObject, MovieObjectFile, ObjectRef,
    PlaybackType, TitleAccess,
};

pub fn hdmv(object_id: u16) -> ObjectRef {
    ObjectRef::Hdmv(HdmvRef { playback_type: PlaybackType::Interactive, object_id })
}

pub fn bdj(name: &str) -> ObjectRef {
    ObjectRef::Bdj(BdjRef { playback_type: PlaybackType::Interactive, name: name.into() })
}

pub fn index(first_play: ObjectRef, top_menu: ObjectRef, titles: Vec<ObjectRef>) -> IndexFile {
    let mut index =
        IndexFile::parse(include_bytes!("../fixtures/index.bdmv")).expect("fixture index parses");
    index.first_play.object = first_play;
    index.top_menu.object = top_menu;
    index.titles = titles
        .into_iter()
        .map(|object| IndexTitle { access: TitleAccess::default(), object })
        .collect();
    index
}

pub fn movie(objects: Vec<Vec<HdmvCommand>>) -> MovieObjectFile {
    let objects = objects
        .into_iter()
        .map(|commands| MovieObject {
            resume_intention_flag: true,
            menu_call_mask: false,
            title_search_mask: false,
            commands,
        })
        .collect();
    MovieObjectFile { version: 0x0200, extension_data_start: 0, objects }
}
