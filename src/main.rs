use base64::{engine::general_purpose::STANDARD, Engine};
use celforge::{output::*, *};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
};
const HELP:&str="edit: create {id,w,h,palette,colors}, open path, or {doc,base,key?,target:{frame,layer},ops,observe?}; save path. inspect: since revision or help biped/studio/presets/brush/animation/stamps/session. view: mode full/crop/sheet/auto, rect [x,y,w,h], scale, path, frame. export: prefix. Ops: pixel x y color; line x y x y color; rect/box/ellipse/oval x y w h color; polygon/outline/polyline coordinates color; fill x y color; pattern x y rows; define name rows; stamp name x y; select x y w h; flip x/y; rotate; remap old new; offset x y; translate dx dy; layer id; frame id ms; duplicate/linked new source; link source; detach; pivot x y; duration ms; play loop/once/pingpong; tag name first last direction; visible bool; lock bool; opacity byte; order index; mask rows; copy name x y w h; scale integer; palette_order [indices]. Target range [first,last] is inclusive. edit import path, id, quantize? imports a PNG. Erase with color 0. export floor path and stride optional. Script: one verb per line, JSON literals or bare identifiers.";
#[derive(Default)]
struct Session {
    cine: cinema::Session,
    preview: Option<(u32, String, Vec<u8>)>,
    autosave: bool,
    p: Option<Project>,
    h: History,
    disk: Option<(PathBuf, u64)>,
    seen: BTreeMap<String, (Vec<u8>, Value)>,
    serial: u64,
    calls: u64,
    input_bytes: u64,
    output_bytes: u64,
    image_bytes: u64,
    hits: u64,
    elapsed: u128,
    views: BTreeMap<String, Value>,
}
fn path<'a>(v: &'a Value, k: &str) -> Result<&'a Path> {
    Ok(Path::new(
        v[k].as_str().ok_or(format!("expected {k} path"))?,
    ))
}
struct Reply(Value, Option<Vec<u8>>);
impl Session {
    fn run(&mut self, tool: &str, q: &Value, mcp: bool) -> Result<Reply> {
        if tool == "inspect" && q["metrics"] == true {
            return Ok(Reply(
                json!({"calls":self.calls,"request_bytes":self.input_bytes,"response_bytes":self.output_bytes,"png_bytes":self.image_bytes,"hits":self.hits,"engine_us":self.elapsed,"model_tokens":null}),
                None,
            ));
        }
        let start = std::time::Instant::now();
        let result = self.transaction(tool, q, mcp);
        self.calls += 1;
        self.input_bytes += q.to_string().len() as u64;
        let mut reply = match result {
            Ok(reply) => reply,
            Err(e) => {
                self.output_bytes += json!({"error":e}).to_string().len() as u64;
                self.elapsed += start.elapsed().as_micros();
                return Err(e);
            }
        };
        if q["compact"] == true {
            if let Some(obj) = reply.0.as_object_mut() {
                if obj
                    .get("frames")
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.len() > 8)
                {
                    let n = obj["frames"].as_array().unwrap().len();
                    obj.remove("frames");
                    obj.insert("frame_count".into(), json!(n));
                }
                for k in ["frame_dirty", "target", "verbs"] {
                    obj.remove(k);
                }
            }
        }

        self.output_bytes += reply.0.to_string().len() as u64;
        self.image_bytes += reply.1.as_ref().map_or(0, |x| x.len() as u64);
        if reply.0["seen"] == true {
            self.hits += 1
        }
        self.elapsed += start.elapsed().as_micros();
        Ok(reply)
    }
    fn transaction(&mut self, tool: &str, q: &Value, mcp: bool) -> Result<Reply> {
        if q["cinema"] == true {
            if tool == "edit" {
                let rev = self.cine.edit(q)?;
                self.preview = None;
                return Ok(Reply(json!({"rev":rev}), None));
            }
            let s = self
                .cine
                .shot
                .as_ref()
                .ok_or("open or create a cinematic shot")?;
            return match tool {
                "inspect" => Ok(Reply(
                    json!({"rev":s.rev,"size":[s.w,s.h],"frames":s.frames,"fps":s.fps,"layers":s.layers.iter().map(|l|&l.name).collect::<Vec<_>>(),"lights":s.lights.len(),"warnings":s.warnings(),"chains":s.chains.len(),"inserts":s.inserts.iter().map(|c|json!([c.name,c.start,c.shot.frames])).collect::<Vec<_>>(),"meshes":s.layers.iter().filter_map(|l|l.mesh.as_ref().map(|m|json!({"name":l.name,"triangles":m.triangles.len(),"poses":m.poses.len()}))).collect::<Vec<_>>(),"empty":s.layers.iter().filter(|l|l.paint.is_empty()).map(|l|&l.name).collect::<Vec<_>>() }),
                    None,
                )),
                "view" => {
                    let f = u32::try_from(q["frame"].as_u64().unwrap_or(0))
                        .map_err(|_| "invalid frame")?;
                    let pass = q["pass"].as_str().unwrap_or("beauty");
                    let [x, y, w, h]: [usize; 4] = if let Some(r) = q.get("rect") {
                        serde_json::from_value(r.clone()).map_err(|_| "bad rect")?
                    } else {
                        [0, 0, s.w, s.h]
                    };
                    if x >= s.w || y >= s.h || w == 0 || h == 0 || w > s.w - x || h > s.h - y {
                        return err("invalid crop");
                    }
                    // Retain at most one native RGBA frame for overlapping inspection crops.
                    if !matches!(&self.preview, Some((frame, kind, _)) if *frame == f && kind == pass) {
                        self.preview = None;
                        self.preview = Some((f, pass.to_owned(), s.render(f, pass)?));
                    }
                    let raw = &self.preview.as_ref().unwrap().2;
                    let bytes = if w == s.w && h == s.h {
                        png(w, h, raw)?
                    } else {
                        let mut crop = Vec::new();
                        for row in y..y + h {
                            let i = (row * s.w + x) * 4;
                            crop.extend_from_slice(&raw[i..i + 4 * w])
                        }
                        png(w, h, &crop)?
                    };
                    let mut r = json!({"rev":s.rev,"frame":f,"pass":pass,"rect":[x,y,w,h]});
                    if mcp {
                        Ok(Reply(r, Some(bytes)))
                    } else {
                        let dst = q["path"].as_str().unwrap_or("preview.png");
                        fs::write(dst, bytes).map_err(|e| e.to_string())?;
                        r["path"] = json!(dst);
                        Ok(Reply(r, None))
                    }
                }
                "export" => {
                    s.export(path(q, "path")?, q["sequence"] == true)?;
                    Ok(Reply(
                        json!({"frames":s.frames,"fps":s.fps,"path":q["path"]}),
                        None,
                    ))
                }
                _ => err("unknown cinematic tool"),
            };
        }
        let edit = tool == "edit"
            && ["ops", "script", "history"]
                .iter()
                .any(|k| q.get(*k).is_some());
        if edit && (self.autosave || q.get("observe").is_some()) {
            let old = self.p.clone();
            let history = self.h.clone();
            let result = self.execute(tool, q, mcp).and_then(|r| {
                if self.autosave {
                    let (file, rev) = self.disk.as_mut().ok_or("no disk target")?;
                    let p = self.p.as_ref().unwrap();
                    p.save(file, Some(*rev))?;
                    *rev = p.rev;
                }
                Ok(r)
            });
            if result.is_err() {
                self.p = old;
                self.h = history;
                self.views.clear();
                self.seen.clear()
            }
            return result;
        }
        self.execute(tool, q, mcp)
    }
    fn execute(&mut self, tool: &str, q: &Value, mcp: bool) -> Result<Reply> {
        if (tool == "inspect" && (q.get("motion_ref").is_some() || q.get("refs").is_some()))
            || (tool == "view" && q.get("ref").is_some())
        {
            return err("reference library unavailable in CelForge Test");
        }
        if tool == "inspect" && q.get("help").is_some() {
            let help=match q["help"].as_str(){
            Some("cinema")=>"cinema:true on all tools. edit open .cine or create v3, base + patch {layer, lights, camera, wind, chains}, or patch.pan [[start,x,y],[end,x,y]] for a smooth replacement camera track, history undo/redo, save path. view frame (from 0), pass beauty/albedo/normal/light/depth/physics/mesh, rect optional. export path .apng, sequence optional.",
            Some("biped")=>"cinema:true patch.gait {layer,action,options,vertices:[[joint,[dx,dy]],...],origin,scale,travel?,trajectory?} binds a single rest mesh. For sprites use biped action options, joint name x y on target frame, bake_motion on blank timeline. inspect motion rig/pose/check, ms optional. view silhouette/onion/sampled.",
            Some("animation")=>"frame id ms; duplicate/linked new source; target.range [first,last]; link source; detach; duration ms; pivot x y; tag name first last direction; play loop/once/pingpong. view mode sampled, count optional.",
            Some("presets")=>"preset track action x y dx dy replaces the named track across the timeline. Actions: breath walk run jump turn sit stand reach hug wave blink talk react. Use follow or limb to bake. reset weather/clips/rig clears metadata, not pixels.",
            Some("studio")=>"at frame layer; clip name [ops]; use name; note key text; timeline frames fps; pose name x y; follow name; limb a b radius color; glow anchor radius from color; wind acceleration; gust start_ms end_ms peak; obstacle x y w h; chain root length radius stiffness drag color; bone a b length; contact name floor speed; particles burst/rain/snow/fire/smoke/leaves/dust/water/magic x y count speed lifetime_ms seed color. Motion draws all frames immediately. inspect diagnostics/summary/metrics true. view review/motion/difference/lighting count 2..12.",
 Some("brush")=>"curve x y controlX controlY endX endY color; taper x y endX endY radius color; cluster x y radius seed color; texture from percent seed color; shade/rimlight/shadow dx dy color; light x y radius from color; scatter stamp x y w h count seed; variant dest source x/y",
 Some("stamps")=>"define name [base36 rows], . skips and 0 erases; stamp name x y; repeat name x y count dx dy; copy name x y w h; select x y w h; mask [1/. rows].",
            Some("session")=>"edit create {id,w,h,palette,colors}; open path with autosave:true for shared revision-checked commits; save path for staged projects; history undo/redo with base. inspect since revision.",
            _=>HELP};
            return Ok(Reply(json!({"help":help}), None));
        }
        if tool == "edit" {
            if q.get("import").is_some() {
                let s = import::png(path(q, "import")?, ident(&q["id"])?, q["quantize"] == true)?;
                *self = Session {
                    p: Some(Project::new(s)),
                    ..Default::default()
                };
                return Ok(Reply(json!({"rev":0}), None));
            }
            if let Some(c) = q.get("create") {
                let state = State::create(
                    ident(&c["id"])?,
                    c["w"].as_u64().ok_or("width")? as usize,
                    c["h"].as_u64().ok_or("height")? as usize,
                    serde_json::from_value(c["palette"].clone())
                        .map_err(|_| "expected RGBA palette")?,
                    serde_json::from_value(c.get("colors").cloned().unwrap_or(json!({})))
                        .map_err(|_| "color map")?,
                )?;
                *self = Session {
                    p: Some(Project::new(state)),
                    ..Default::default()
                };
                return Ok(Reply(json!({"rev":0}), None));
            }
            if q.get("open").is_some() {
                let path = path(q, "open")?;
                let p = Project::load(path)?;
                let rev = p.rev;
                *self = Session {
                    disk: Some((path.into(), rev)),
                    autosave: q["autosave"] == true,
                    p: Some(p),
                    ..Default::default()
                };
                return Ok(Reply(json!({"rev":rev}), None));
            }
        }
        let p = self.p.as_mut().ok_or("create or open a project first")?;
        let mut receipt = json!({"rev":p.rev});
        let observe = match tool {
            "edit" => {
                if q.get("save").is_some() {
                    let path = path(q, "save")?;
                    let expected = self
                        .disk
                        .as_ref()
                        .filter(|(k, _)| k == path)
                        .map(|(_, r)| *r);
                    p.save(path, expected)?;
                    self.disk = Some((path.into(), p.rev));
                } else if let Some(action) = q["history"].as_str() {
                    if q["base"].as_u64() != Some(p.rev) {
                        return err("stale revision");
                    }
                    if !matches!(action, "undo" | "redo") {
                        return err("expected undo or redo");
                    }
                    receipt = p.history(action == "undo", &mut self.h)?
                } else {
                    let mut tx = q.clone();
                    if let Some(script) = q["script"].as_str() {
                        let mut ops = vec![];
                        for line in script.lines().map(str::trim).filter(|s| !s.is_empty()) {
                            let words = line.split_ascii_whitespace().collect::<Vec<_>>();
                            if let ["range", first, last] = words.as_slice() {
                                if !ops.is_empty() {
                                    return err("range goes before drawing commands");
                                }
                                tx["target"]["range"] = json!([first, last]);
                                continue;
                            }
                            ops.push(Value::Array(
                                line.split_ascii_whitespace()
                                    .map(|w| serde_json::from_str(w).unwrap_or_else(|_| json!(w)))
                                    .collect(),
                            ))
                        }
                        tx["ops"] = json!(ops)
                    }
                    receipt = p.apply(&tx, &mut self.h)?
                }
                q.get("observe")
            }
            "inspect" => {
                let s = &p.state;
                return Ok(Reply(
                    if q.get("motion").is_some(){json!({"rev":p.rev,"motion":s.motion_report(q)?})} else if q["diagnostics"] == true {
                        json!({"rev":p.rev,"diagnostics":s.diagnostics()?})
                    } else if q["summary"] == true {
                        json!({"rev":p.rev,"doc":s.id,"frames":s.frames.len(),"layers":s.layers.len(),"notes":s.studio.notes,"clips":s.studio.clips.keys().collect::<Vec<_>>(),"tracks":s.studio.anchors.keys().collect::<Vec<_>>(),"stamps":s.stamps.keys().collect::<Vec<_>>()})
                    } else if let Some(since) = q["since"].as_u64() {
                        json!({"rev":p.rev,"changes":p.changes.iter().filter(|c|c["rev"].as_u64()>Some(since)).collect::<Vec<_>>()})
                    } else {
                        json!({"rev":p.rev,"doc":s.id,"size":[s.w,s.h],"palette":s.palette,"colors":s.colors,"layers":s.layers,"frames":s.frames,"tags":s.tags,"play":s.play})
                    },
                    None,
                ));
            }
            "view" => Some(q),
            "export" => {
                export(&p.state, path(q, "prefix")?)?;
                if q.get("floor").is_some() {
                    ground(
                        &p.state,
                        path(q, "floor")?,
                        q["stride"].as_i64().unwrap_or(3).clamp(-512, 512) as i32,
                        q["speed"].as_f64().or_else(||p.state.biped_speed()),q["period"].as_u64().unwrap_or(9).min(257) as i32,q["trajectory"]==true,
                    )?;
                }
                return Ok(Reply(receipt, None));
            }
            _ => return err("unknown tool"),
        };
        let Some(v) = observe else {
            return Ok(Reply(receipt, None));
        };
        let mode = v["mode"].as_str().unwrap_or("full");
        if mode == "none" {
            return Ok(Reply(receipt, None));
        }
        let mut view_key = v.clone();
        if let Some(obj) = view_key.as_object_mut() {
            for key in ["path", "repeat", "handle"] {
                obj.remove(key);
            }
        }
        let signature = json!([p.rev, view_key]);
        if tool == "view"
            && v["repeat"] != true
            && v["handle"]
                .as_str()
                .is_some_and(|h| self.views.get(h) == Some(&signature))
        {
            receipt["seen"] = json!(true);
            return Ok(Reply(receipt, None));
        }
        let cached = q["key"]
            .as_str()
            .and_then(|k| p.observations.get(k))
            .cloned();
        let s = &p.state;
        let f = v["frame"]
            .as_str()
            .or(q["target"]["frame"].as_str())
            .unwrap_or("f1");
        if !s.frames.iter().any(|frame| frame.id == f) {
            return err("unknown view frame");
        }
        let scale = v["scale"].as_u64().unwrap_or(1) as usize;
        let (bytes, params) = if let Some((params, bytes)) = cached {
            (bytes, params)
        } else if mode=="silhouette"{s.silhouette()?} else if mode == "sampled" {
            let count = v["count"].as_u64().unwrap_or(8);
            if !(2..=32).contains(&count) || s.w * s.h * count as usize > 4_000_000 {
                return err("invalid sample count");
            }
            let total: u128 = s.sequence().iter().map(|&i| s.frames[i].ms as u128).sum();
            let mut strip = vec![0; s.w * s.h * 4 * count as usize];
            let mut samples = vec![];
            for i in 0..count {
                let t = total * i as u128 / (count - 1) as u128;
                let f = &s.frames[s.seek(t)];
                samples.push(json!({"id":f.id,"ms":t as u64,"duration":f.ms}));
                let frame = s.render(&f.id);
                for y in 0..s.h {
                    let dst = (y * count as usize + i as usize) * s.w * 4;
                    strip[dst..dst + s.w * 4]
                        .copy_from_slice(&frame[y * s.w * 4..(y + 1) * s.w * 4])
                }
            }
            (
                png(s.w * count as usize, s.h, &strip)?,
                json!({"samples":samples,"size":[s.w,s.h]}),
            )
        } else if matches!(mode, "review" | "difference" | "motion" | "lighting") {
            s.review(v["count"].as_u64().unwrap_or(8) as usize, mode)?
        } else if mode == "sheet" {
            let (b, meta) = sheet(s, false)?;
            (b, meta)
        } else {
            let rect = match mode {
                "full"|"onion" => [0, 0, s.w, s.h],
                "crop" => {
                    serde_json::from_value(v["rect"].clone()).map_err(|_| "expected crop rect")?
                }
                "auto" => {
                    serde_json::from_value(receipt["dirty"].clone()).unwrap_or([0, 0, s.w, s.h])
                }
                _ => return err("unknown view mode"),
            };
            let mut pixels = if mode=="onion"{s.onion(f)}else{s.render(f)};
            if let Some(bg) = v.get("background") {
                let bg: [u8; 3] =
                    serde_json::from_value(bg.clone()).map_err(|_| "background expects RGB")?;
                for px in pixels.chunks_exact_mut(4) {
                    let a = px[3] as u32;
                    for j in 0..3 {
                        px[j] = ((px[j] as u32 * a + bg[j] as u32 * (255 - a) + 127) / 255) as u8
                    }
                    px[3] = 255
                }
            }

            if v["text_only"] == true {
                return Ok(Reply(
                    json!({"receipt":receipt,"opaque_pixels":pixels.chunks_exact(4).filter(|v|v[3]>0).count(),"size":[s.w,s.h],"limitation":"occupancy cannot grade appearance"}),
                    None,
                ));
            }
            (
                crop(s, &pixels, rect, scale)?,
                json!({"rect":rect,"scale":scale,"frame":f,"background":v["background"]}),
            )
        };
        if tool == "edit" {
            if let Some(key) = q["key"].as_str() {
                p.observations
                    .entry(key.into())
                    .or_insert_with(|| (params.clone(), bytes.clone()));
            }
        }
        let client = v["client"].as_str().unwrap_or("session");
        if v["repeat"] != true
            && v["handle"].as_str().is_some_and(|k| {
                self.seen
                    .get(k)
                    .is_some_and(|(b, m)| b == &bytes && m == &json!([client, params]))
            })
        {
            receipt["seen"] = json!(true);
            return Ok(Reply(receipt, None));
        }
        self.serial += 1;
        let handle = format!("{}-{}", p.rev, self.serial);
        if self.seen.len() >= 32
            || self.seen.values().map(|(b, _)| b.len()).sum::<usize>() + bytes.len() > 16_000_000
        {
            self.views.clear();
            self.seen.clear()
        }
        if tool == "view" {
            self.views.insert(handle.clone(), signature);
        }
        self.seen
            .insert(handle.clone(), (bytes.clone(), json!([client, params])));
        receipt["view"] = params;
        receipt["handle"] = json!(handle);
        if mcp {
            Ok(Reply(receipt, Some(bytes)))
        } else {
            let dst = v["path"].as_str().unwrap_or("preview.png");
            fs::write(dst, &bytes).map_err(|e| e.to_string())?;
            self.image_bytes += bytes.len() as u64;
            receipt["path"] = json!(dst);
            Ok(Reply(receipt, None))
        }
    }
}
fn handle(session: &mut Session, msg: &Value, mcp: bool) -> Option<Value> {
    if !mcp {
        return Some(
            match session.run(msg["tool"].as_str().unwrap_or("edit"), msg, false) {
                Ok(r) => r.0,
                Err(e) => json!({"error":e}),
            },
        );
    }
    let id = msg.get("id")?;
    let result = match msg["method"].as_str().unwrap_or("") {
        "initialize" => {
            json!({"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"CelForge Cinematics","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => {
            json!({"tools":([("edit","Create or edit a revisioned project. For cinematic shots use cinema:true and inspect help cinema or biped"),("inspect","Read metadata, changes since revision, or help"),("view","Observe full, crop, review, motion, difference or pose sheet PNG"),("export","Write PNG, APNG and trimmed atlas + JSON")].map(|(name,description)|json!({"name":name,"description":description,"inputSchema":{"type":"object","additionalProperties":true}})))})
        }
        "tools/call" => match session.run(
            msg["params"]["name"].as_str().unwrap_or(""),
            &msg["params"]["arguments"],
            true,
        ) {
            Ok(Reply(v, b)) => {
                let mut content = vec![json!({"type":"text","text":v.to_string()})];
                if let Some(bytes) = b {
                    content.push(json!({"type":"image","mimeType":"image/png","data":STANDARD.encode(bytes)}))
                }
                json!({"content":content})
            }
            Err(e) => json!({"isError":true,"content":[{"type":"text","text":e}]}),
        },
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"unknown method"}}),
            )
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
fn main() {
    let mcp = std::env::args().nth(1).as_deref() == Some("mcp");
    let mut session = Session::default();
    for line in io::stdin().lock().lines().map_while(|r| r.ok()) {
        if line.trim().is_empty() {
            continue;
        }
        let r = if line.len() > 4_000_000 {
            Some(json!({"error":"request too large"}))
        } else {
            match serde_json::from_str(&line) {
                Ok(v) => handle(&mut session, &v, mcp),
                Err(e) => Some(json!({"error":e.to_string()})),
            }
        };
        if let Some(v) = r {
            println!("{v}");
            let _ = io::stdout().flush();
        }
    }
}
