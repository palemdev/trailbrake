//! join OUT.images IN.images:LAYER,LAYER ...: one file of plants' sheets from some layers of others. All were made by tools/images/pack.
use std::error::Error;
use tb_types::Images;

fn main() -> Result<(), Box<dyn Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [out, parts @ ..] = &words[..] else { return Err("say join OUT IN:LAYER,LAYER ...".into()) };
    let (mut blocks, mut layers, mut side) = (Vec::new(), 0, 0);
    for part in parts {
        let (path, wanted) = part.rsplit_once(':').ok_or("each file needs its layers")?;
        let file = scenery::ImageFile::read(std::fs::read(path)?).map_err(|error| format!("{path}: {error}"))?;
        if file.kind != Images::Plants || (side != 0 && side != file.side) {
            return Err(format!("{path} is of another kind or size").into());
        }
        side = file.side;
        let long = file.blocks().len() / file.layers as usize;
        for number in wanted.split(',') {
            let from = number.parse::<usize>()? * long;
            blocks.extend_from_slice(file.blocks().get(from..from + long).ok_or(format!("{path} has no layer {number}"))?);
            layers += 1;
        }
    }
    let bytes = scenery::write_images(Images::Plants, side, layers, &blocks);
    scenery::ImageFile::read(bytes.clone()).map_err(|error| format!("the game wouldn't take it: {error}"))?;
    std::fs::write(out, bytes)?;
    Ok(())
}
