//! Select layer files inside one archive. A job may refer only to members
//! beneath its own directory. A missing member must never trigger a disk read.
use super::{
    DRILL, GERBER, GerberJob, Import, JOB, Job, Loaded, Source, check_count, matches, original,
};
use std::path::Path;
use tiara_artwork::{FabricationBundle, FabricationFile};

pub(super) fn layers(archive: &Path, bundle: &FabricationBundle) -> Result<Loaded, String> {
    let files = &bundle.files;
    let mut jobs = files
        .iter()
        .filter(|file| matches(Path::new(&file.path), JOB));
    if let Some(job) = jobs.next() {
        if jobs.next().is_some() {
            return Err("The ZIP contains multiple Gerber jobs. Open one job separately.".into());
        }
        return listed(archive, files, job);
    }

    let loose = files
        .iter()
        .filter(|file| {
            let path = Path::new(&file.path);
            matches(path, GERBER) || matches(path, DRILL)
        })
        .collect::<Vec<_>>();
    if loose.is_empty() {
        return Err("The ZIP contains no supported Gerber or drill layers.".into());
    }
    check_count(loose.len())?;
    let layers = loose
        .into_iter()
        .map(|file| Source::loose(archive.to_owned(), file.path.clone()).decode(&file.bytes))
        .collect::<Result<_, String>>()?;
    Ok(Loaded { layers, job: None })
}

fn listed(
    archive: &Path,
    files: &[FabricationFile],
    job: &FabricationFile,
) -> Result<Loaded, String> {
    let manifest = GerberJob
        .import(&job.bytes)
        .map_err(|why| format!("{}: {why}", job.path))?;
    check_count(manifest.layers.len())?;
    let folder = job.path.rfind('/').map_or("", |last| &job.path[..=last]);
    let layers = manifest
        .layers
        .into_iter()
        .map(|layer| {
            let name = format!("{folder}{}", layer.path);
            let file = files.iter().find(|f| f.path == name).ok_or_else(|| {
                format!("{} refers to a file missing from the ZIP: {name}", job.path)
            })?;
            Source::listed(archive.to_owned(), layer)?.decode(&file.bytes)
        })
        .collect::<Result<_, String>>()?;
    Ok(Loaded {
        layers,
        job: Some(Job {
            path: archive.to_owned(),
            text: original(&job.bytes)?,
        }),
    })
}
