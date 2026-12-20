//! EDU-SEAM(S3): a picture's SVG version (`PictureFill.svg`) is written as an `asvg:svgBlip`
//! next to its raster and read back, with its tags (edu/docs/SEAMS.md).

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_engine::Session;
use deckcraft_model::style::PictureFill;
use deckcraft_model::{Shape, ShapeKind, Xfrm};

const SVG: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'><rect width='10' height='10' fill='#ff0000'/></svg>";

fn png() -> Vec<u8> {
    let mut out = Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 2, image::Rgb([200, 20, 20])))
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("png");
    out.into_inner()
}

#[test]
fn a_pictures_svg_version_round_trips_as_svg_blip_with_its_tags() {
    let mut s = Session::new();
    deckcraft_engine::sample::open_sample(&mut s).expect("sample");
    let mut p = s.doc().expect("doc").doc.as_ref().clone();
    let media = p.add_media("image1.png", "image/png", png()).expect("png");
    let svg = p.add_media("image2.svg", "image/svg+xml", SVG.to_vec()).expect("svg");
    let tags = vec![("EDU_KIND".to_string(), "edu.code".to_string())];
    let id = p.alloc_id().expect("id");
    let picture = Shape {
        id: deckcraft_model::ShapeId(id),
        name: "Code".into(),
        xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)),
        kind: ShapeKind::Picture { fill: PictureFill { media, svg: Some(svg), ..Default::default() } },
        tags: tags.clone(),
        ..Default::default()
    };
    Arc::make_mut(&mut p.slides[0]).shapes.push(picture);

    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).expect("zip");
    let mut slide = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut slide).expect("read");
    assert!(slide.contains("svgBlip"), "the slide names the SVG version");
    let svg_parts =
        (0..zip.len()).filter(|i| zip.by_index(*i).is_ok_and(|f| f.name().starts_with("ppt/media/") && f.name().ends_with(".svg"))).count();
    assert_eq!(svg_parts, 1);

    let back = deckcraft_pptx::import(&bytes).expect("import");
    let shape = back.slides[0].shapes.iter().find(|sh| sh.name == "Code").expect("picture back");
    let ShapeKind::Picture { fill } = &shape.kind else { panic!("not a picture: {:?}", shape.kind) };
    let svg_back = fill.svg.and_then(|id| back.media(id)).expect("SVG version back");
    assert_eq!(svg_back.data.as_slice(), SVG);
    assert_eq!(svg_back.content_type, "image/svg+xml");
    assert_ne!(fill.svg, Some(fill.media), "the raster stays separate");
    assert_eq!(shape.tags, tags);
}
