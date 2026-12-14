"use strict";
const $ = id => document.getElementById(id);
const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;
const win = window.__TAURI__.window.getCurrentWindow();
const input = $("prompt");
const guideIcon = $("glyph").getAttribute("d");
let recording=null;
let phase="ready", lastTask="";
let target = null, mode = "guide", job = null, session = null;
const report = (message, error = false) => {
  $("status").textContent = message;
  $("status").classList.toggle("error", error);
};
const messages = {
  whisper_config:"Yerel Whisper yapılandırılmamış. Ses ayarlarını kontrol et.",
  missing_api_key:"OpenAI sesi için OPENAI_API_KEY gerekli.",
  mic_missing:"Mikrofon bulunamadı.",
  mic_permission:"Mikrofon erişimine izin ver.",
  no_speech:"Konuşma algılanmadı.",
  speech_limit:"Tek seferde en fazla 59 saniye konuş.",
  speech_connection:"Ses hizmetine erişilemedi.",
  codex_not_found:"Codex CLI bulunamadı.",
  codex_profile_not_isolated:"Codex oturumunda başka araçlar var. Yerel modu kullan.",
  codex_failed:"Codex isteği tamamlanamadı. Oturumunu kontrol et.",
  codex_timeout:"Codex zaman aşımına uğradı.",
  correction_rejected:"Düzeltme işlenemedi. Yeni bir komut ver.",
  screen_permission_required:"macOS ekran kaydı izni gerekiyor.",
  invalid_action:"İşlem desteklenmiyor. Metin tek satır ve en fazla 500 karakter olmalı.",
  capture_unavailable:"Görüntü alınamadı. Uygulama yakalamaya izin vermiyor olabilir.",
  point_covered:"Hedef başka bir pencereyle örtüşüyor.",
  text_field_required:"Önce bir yazı alanına tıkla.",
  stale_frame:"Görüntü eskidi. Yeniden seç.",
  wayland_capture_unavailable:"Pencere kontrolü için X11 gerekiyor. Metin modunu deneyebilirsin.",
  x11_unavailable:"X11 veya python3-xlib bulunamadı.",
  user_active:"Fare veya klavye kullanımda. İşlem durdu.",
  protected:"Bu alan korumalı.",
  target_inactive:"Odak değişti. Hedefi yeniden seç.",
  target_unavailable:"Pencere kapandı. Yeni bir hedef seç.",
  target_changed:"Belge değişti. İşlem duraklatıldı.",
  stopped:"Durduruldu",
  result_uncertain_do_not_retry:"Sonuç doğrulanamadı. Belgeyi kontrol et.",
  accessibility_permission_required:"macOS Erişilebilirlik izni gerekiyor.",
  install_python3_gi_and_gir1_2_atspi_2_0:"Linux için AT-SPI ve Python GI gerekiyor.",
  read_only:"Bu alan salt okunur.",
  shortcut_unavailable:"Kısayol kullanılamıyor. Başka bir tane seç.",
  document_too_large:"Daha kısa bir belge seç.",
  overlay_unavailable:"İşaretleme açılamadı."
};
function explain(e) {
  const name = String(e);
  return messages[name.replaceAll(".","_")] || "İşlem tamamlanamadı · " + name.slice(0,65);
}

const scheme = matchMedia("(prefers-color-scheme: dark)");
const reduced = matchMedia("(prefers-reduced-transparency: reduce)");
const contrast = matchMedia("(forced-colors: active)");
let appearanceId = 0;
async function appearance() {
  const id = ++appearanceId;
  const dark = $("theme").value === "system" ? scheme.matches : $("theme").value === "dark";
  document.documentElement.dataset.tone = dark ? "dark" : "light";
  const enabled = $("glass").checked && !reduced.matches && !contrast.matches;
  const supported = await invoke("material",{enabled,dark}).catch(()=>false);
  if (id === appearanceId) document.documentElement.dataset.glass = enabled && supported;
}
for (const query of [scheme,reduced,contrast]) query.addEventListener("change",appearance);
$("theme").value = localStorage.getItem("theme") || "system";
$("glass").checked = localStorage.getItem("glass") !== "false";
for (const id of ["theme","glass"]) $(id).onchange = () => {
  localStorage.setItem(id, id === "theme" ? $(id).value : String($(id).checked));
  appearance();
};
appearance();
$("hotkey").value = localStorage.getItem("keys") || "Ctrl+Shift+F8";
$("hotkey").onchange = async () => {
  const keys = $("hotkey").value;
  try {
    await invoke("shortcut",{keys});
    localStorage.setItem("keys",keys);
  } catch(e) {report(explain(e),true);}
};
$("hotkey").onchange();

new ResizeObserver(() => {
  const height = Math.ceil($("panel").getBoundingClientRect().height);
  invoke("resize_panel",{height}).catch(()=>{});
}).observe($("panel"));

function expand(name) {
  for (const [section,button] of [["windows","choose"],["options","settings"]]){
    $(section).hidden = name !== section;
    $(button).setAttribute("aria-expanded", String(name===section));
  }
}

function controls(running) {
  $("submit").hidden = running;
  $("stop").hidden = !running;
  $("resume").hidden = true;
  if (!running) {
    phase="ready";
    clearFrame();
    clearScreen();
    $("summary").textContent="";
    $("preview").textContent="";
    for(const id of ["pairing","consent","review","correct"]) $(id).hidden=true;
    $("code").value = "";
  }
}
function reset(reason) {
  endVoice();
  job=null;
  session=null;
  controls(false);
  report(reason);
}
async function cancel() {
  reset("Durduruldu");
  await invoke("stop");
}
listen("halted",e => {
  if(e.payload==="stopped" && !job && !recording) return;
  reset(explain(e.payload));
  $("resume").hidden = e.payload !== "target_inactive";
});
listen("activity",e => {
  if(e.payload === session) report("MCP · İşlem doğrulandı");
});
$("stop").onclick=cancel;
$("close").onclick=async()=>{await cancel();await win.close();};
$("minimize").onclick=async()=>{await cancel();await win.minimize();};
$("settings").onclick=()=>expand($("options").hidden?"options":null);
$("code").onclick=()=> $("code").select();

async function list() {
  $("list").textContent="Pencereler aranıyor…";
  try {
    const targets=await invoke(isScreen()?"windows":"targets");
    $("list").replaceChildren();
    if (!targets.length) $("list").textContent=isScreen()?"Açık ve görünür bir uygulama penceresi seç.":"Not Defteri, TextEdit veya Mousepad açıp Yenile’ye bas.";
    for(const item of targets){
      const option=document.createElement("button");
      option.textContent=item.app+" · "+item.title;
      option.onclick=async()=>{
        if(job || recording) await cancel();
        target=item;
        $("choose").querySelector("span").textContent=item.title||item.app;
        expand(null);
        report("Hazır · "+item.app);
        input.focus();
      };
      $("list").appendChild(option);
    }
  } catch(e){$("list").textContent=explain(e);}
}
$("refresh").onclick=list;
$("choose").onclick=()=>{
  if(!$("windows").hidden){expand(null);return;}
  expand("windows");
  list();
};
async function selectMode(next) {
  if(job || recording) await cancel();
  mode=next;
  for(const name of ["guide","act"]) $(name).setAttribute("aria-pressed",String(name===mode));
  $("dot").toggleAttribute("hidden",mode!=="guide");
  $("glyph").setAttribute("d",mode==="guide"?guideIcon:"M12 20V4m-7 7 7-7 7 7");
  $("submit").setAttribute("aria-label",mode==="guide"?"Hedefi göster":isScreen()?"Pencereyi önizle":"Metni ekle");
  report(mode==="guide"?"Göster · Belge değişmez":isScreen()?"Uygula · Her adım onaylı":"Uygula · Metin sona eklenir");
}
$("guide").onclick=()=>selectMode("guide");
$("act").onclick=()=>selectMode("act");
$("provider").onchange=async()=>{
  if(job || recording) await cancel();
  const external=$("provider").value==="mcp";
  $("privacy").textContent=external?
    "Oturum koduyla eşlenen ajan belgenin metnini okuyabilir. Uygula modunda metin ekleyebilir.":
    "Yerel modda yazdığın metin aynen eklenir. Belge içeriği cihazında kalır.";
  input.placeholder=external?"Eşleme başlatmak için sağa bas":"Eklenecek metni yaz…";
  target=null;
  $("agentName").textContent=external?"MCP":isScreen()?"Pencere":$("provider").value==="local"?"Yerel":"Codex";
  $("choose").querySelector("span").textContent="Pencere seç";
  if(isScreen()){
    input.placeholder="Bir işlem tarif et veya hedefi seç…";
    $("privacy").textContent="Pencereyi seç. Yerel bir adım hazırla veya ekran görüntüsünü onaylayıp Codex’e gönder.";
  }
  if($("provider").value==="codex") {
    $("privacy").textContent="Göndermeden önce belge ve görüntü paylaşımını, yazmadan önce öneriyi onaylarsın.";
    input.placeholder="Codex’e komut ver…";
  }
  $("share").hidden=$("provider").value!=="codex";
  input.disabled=external;
  $("mic").disabled=external;
  $("submit").setAttribute("aria-label",mode==="guide"?"Hedefi göster":isScreen()?"Pencereyi önizle":"Metni ekle");
  report(external?"MCP · Eşleme bekleniyor":isScreen()?"Başlamak için pencere seç":$("provider").selectedOptions[0].textContent+" · Hazır");
};
async function execute(resume=false) {
  if(job || recording) return;
  if(!target){expand("windows");await list();return;}
  const external=$("provider").value==="mcp";
  const text=input.value;
  const codex=$("provider").value==="codex";
  if(codex && !text.trim()){input.focus();return;}
  if(!isScreen() && !external && !resume && mode==="act" && !text){input.focus();return;}
  expand(null);
  const nonce=crypto.randomUUID();
  job=nonce;
  controls(true);
  report("Hedef doğrulanıyor…");
  try{
    if(isScreen()){await openScreen(nonce);return;}
    const started=await invoke("start",{job:nonce,target,mode,external});
    if(job!==nonce) return;
    session=started.session;
    if(external) {
      $("pairNote").textContent="Bu kod seçili belgeye erişim verir.";
      $("code").value=started.pairing;
      $("pairing").hidden=false;
      report("MCP · Oturum açık");
    }else if(codex){
      clearFrame();
      if($("capture").checked) {
        report("Pencere görüntüsü hazırlanıyor…");
        const frame=await invoke("preview",{job:nonce});
        if(job!==nonce)return;
        $("frame").src=frame;
        $("frame").hidden=$("omit").hidden=false;
        $("send").textContent="Metni ve görüntüyü gönder";
      }
      $("consent").hidden=false;
      phase="consent";
      report("Codex · Paylaşım onayı bekliyor");
    }else if(mode==="guide") report("Yazı alanı işaretlendi");
    else if(resume){await cancel();report("Hedef doğrulandı. Metni kontrol et.");}
    else {
      report("Metin ekleniyor…");
      await invoke("local_action",{job:nonce,action:{tool:"type_text",text}});
      if(job!==nonce)return;
      await cancel();
      if(input.value===text){input.value="";fit();}
      report("Metin eklendi ve doğrulandı");
    }
  }catch(e){
    if(job!==nonce)return;
    await cancel();
    report(explain(e),true);
    $("resume").hidden=!["target_inactive","target_changed"].includes(String(e));
  }
}
$("submit").onclick=()=>execute();
$("resume").onclick=()=>execute(true);
function fit(){input.style.height="auto";input.style.height=Math.min(108,input.scrollHeight)+"px";}
input.oninput=fit;
input.onkeydown=e=>{
  if(e.key==="Enter"&&!e.shiftKey&&!e.isComposing&&!e.repeat){
    e.preventDefault();
    if(phase==="thinking"||phase==="writing") correct(); else execute();
  }
};
window.onkeydown=e=>{if(e.key==="Escape"){expand(null);if(job || recording)cancel();}};

function clearFrame(){
  $("frame").removeAttribute("src");
  $("frame").hidden=$("omit").hidden=true;
  $("send").textContent="Metni gönder";
}
$("omit").onclick=clearFrame;
$("send").onclick=async()=>{
  if(phase!=="consent"||!job||!input.value.trim())return;
  const nonce=job, shareImage=!$("frame").hidden;
  lastTask=input.value;
  input.value="";
  fit();
  clearFrame();
  $("consent").hidden=true;
  phase="thinking";
  $("correct").hidden=false;
  report("Codex · Öneri hazırlanıyor…");
  try{
    const proposal=await invoke("plan_note",{job:nonce,task:lastTask,shareImage});
    if(job!==nonce)return;
    phase="review";
    $("correct").hidden=true;
    $("summary").textContent=proposal.description;
    $("preview").textContent=proposal.lines.join("\n");
    $("review").hidden=false;
    $("approve").hidden=mode!=="act"||!proposal.lines.length;
    report($("approve").hidden?"Codex · Yanıt hazır":"Codex · Yazma onayı bekliyor");
  }catch(e){
    if(job!==nonce)return;
    await cancel();
    if(!input.value){input.value=lastTask;fit();}
    report(explain(e),true);
  }
};
$("again").onclick=async()=>{
  await cancel();
  if(!input.value){input.value=lastTask;fit();}
  input.focus();
  report("Komutunu düzenleyip yeniden gönder");
};
async function correct(){
  const text=input.value.trim();
  if(phase==="writing"){
    await cancel();
    input.value=lastTask+"\nYalnızca kalan satırlar için düzeltme: "+text;
    fit();
    input.focus();
    report("Yazma durdu. Kalan satırları yönlendir.");
  }else if(phase==="thinking"){
    if(!text){input.focus();return;}
    const nonce=job;
    try{
      await invoke(isScreen()?"screen_steer":"steer",{job:nonce,text});
      if(job!==nonce)return;
      lastTask+="\n"+text;
      input.value="";
      fit();
      report("Codex · Düzeltme iletildi");
    }catch{
      if(job===nonce)await cancel();
      report("Düzeltmeyi yeni komut olarak gönder",true);
    }
  }
}
$("correct").onclick=correct;
listen("line_written",e=>{
  const [id,n,total]=e.payload;
  if(job===id)report("Satır doğrulandı · "+n+" / "+total);
});
$("approve").onclick=async()=>{
  if(phase!=="review"||!job)return;
  const nonce=job;
  phase="writing";
  $("review").hidden=true;
  $("correct").hidden=false;
  report("Codex · Yazılıyor…");
  try{
    const n=await invoke("approve_note",{job:nonce});
    if(job!==nonce)return;
    await cancel();
    report(n+" satır eklendi ve doğrulandı");
  }catch(e){
    if(job!==nonce)return;
    await cancel();
    report(explain(e),true);
  }
};

$("speech").onchange=()=>{
  const cloud=$("speech").value==="cloud";
  $("language").disabled=cloud;
  $("audioInfo").textContent=cloud?"Basılı tuttuğunda ses OpenAI’a gönderilir. Otomatik dil algılama ve ayrı API ücretleri geçerlidir.":"Ses cihazında işlenir. OPENSKY_WHISPER_BIN ve OPENSKY_WHISPER_MODEL için tam dosya yollarını ayarla.";
};
function endVoice(){
  if(!recording)return;
  recording=null;
  input.readOnly=false;
  $("mic").setAttribute("aria-pressed","false");
  $("mic").disabled=$("provider").value==="mcp";
  $("speech").disabled=false;
  $("language").disabled=$("speech").value==="cloud";
}
async function micDown(){
  if(recording || $("mic").disabled)return;
  const id=crypto.randomUUID();
  const cloud=$("speech").value==="cloud";
  const language=$("language").value;
  const previous=phase;
  const context=job && ["thinking","writing","review"].includes(previous)?lastTask:"";
  const stopped=job?cancel():Promise.resolve();
  const start=stopped.then(()=>{
    if(recording?.id!==id || !recording.held)throw "no_speech";
    return invoke("mic_begin",{id,cloud,language});
  });
  recording={id,start,cloud,held:true,context,previous};
  input.readOnly=true;
  $("mic").setAttribute("aria-pressed","true");
  $("speech").disabled=$("language").disabled=true;
  controls(true);
  report(cloud?"Dinliyor · Ses OpenAI’a iletiliyor":"Dinliyor · Cihazda işleniyor");
  try{await start;}catch(e){
    if(recording?.id===id){reset("");report(explain(e),true);}
  }
}
async function micUp(){
  if(!recording?.held)return;
  const {id,start}=recording;
  recording.held=false;
  $("mic").setAttribute("aria-pressed","false");
  $("mic").disabled=true;
  report("Mikrofon kapalı · Metin hazırlanıyor…");
  try{
    await start;
    if(recording?.id===id)await invoke("mic_finish",{id});
  }catch(e){if(recording?.id===id){await cancel();report(explain(e),true);}}
}
$("mic").onpointerdown=e=>{
  if(e.button!==0)return;
  $("mic").setPointerCapture(e.pointerId);
  micDown();
};
$("mic").onpointerup=micUp;
$("mic").onpointercancel=()=>{if(recording)cancel();};
$("mic").onlostpointercapture=micUp;
$("mic").onkeydown=e=>{
  if([" ","Enter"].includes(e.key)){e.preventDefault();if(!e.repeat)micDown();}
};
$("mic").onkeyup=e=>{if([" ","Enter"].includes(e.key)){e.preventDefault();micUp();}};
window.addEventListener("blur",()=>{if(recording?.held)cancel();});
listen("partial",({payload:[id,delta]})=>{
  if(recording?.id!==id)return;
  recording.partial=(recording.partial||"")+delta;
  report("OpenAI · "+recording.partial.slice(-44));
});
listen("transcript",({payload:[id,result]})=>{
  if(recording?.id!==id)return;
  const {context,previous}=recording;
  endVoice();
  controls(false);
  if(result.Err){report(explain(result.Err),true);return;}
  const suffix=(input.value.trimEnd()+" "+result.Ok).trim();
  const prefix=previous==="writing"?"Yazılmış kısmı koru. Yalnızca kalan satırlar için düzeltme":"Düzeltme";
  input.value=context?context+"\n"+prefix+": "+suffix:suffix;
  fit();
  input.focus();
  report("Ses metne çevrildi · Göndermeden önce kontrol et");
});
