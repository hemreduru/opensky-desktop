"use strict";
const $ = id => document.getElementById(id);
const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;
const win = window.__TAURI__.window.getCurrentWindow();
const input = $("prompt");
const guideIcon = $("glyph").getAttribute("d");
let target = null, mode = "guide", job = null, session = null;
const report = (message, error = false) => {
  $("status").textContent = message;
  $("status").classList.toggle("error", error);
};
const messages = {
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
    $("pairing").hidden = true;
    $("code").value = "";
  }
}
function reset(reason) {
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
  if(e.payload==="stopped" && !job) return;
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
    const targets=await invoke("targets");
    $("list").replaceChildren();
    if (!targets.length) $("list").textContent="Not Defteri, TextEdit veya Mousepad açıp Yenile’ye bas.";
    for(const item of targets){
      const option=document.createElement("button");
      option.textContent=item.app+" · "+item.title;
      option.onclick=async()=>{
        if(job) await cancel();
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
  if(job) await cancel();
  mode=next;
  for(const name of ["guide","act"]) $(name).setAttribute("aria-pressed",String(name===mode));
  $("dot").toggleAttribute("hidden",mode!=="guide");
  $("glyph").setAttribute("d",mode==="guide"?guideIcon:"M12 20V4m-7 7 7-7 7 7");
  $("submit").setAttribute("aria-label",mode==="guide"?"Hedefi göster":"Metni ekle");
  report(mode==="guide"?"Göster · Belge değişmez":"Uygula · Metin sona eklenir");
}
$("guide").onclick=()=>selectMode("guide");
$("act").onclick=()=>selectMode("act");
$("provider").onchange=async()=>{
  if(job) await cancel();
  const external=$("provider").value==="mcp";
  $("privacy").textContent=external?
    "Oturum koduyla eşlenen ajan belgenin metnini okuyabilir. Uygula modunda metin ekleyebilir.":
    "Yerel modda yazdığın metin aynen eklenir. Belge içeriği cihazında kalır.";
  input.placeholder=external?"Eşleme başlatmak için sağa bas":"Eklenecek metni yaz…";
  input.disabled=external;
  report(external?"MCP · Eşleme bekleniyor":"Yerel metin · Hazır");
};
async function execute(resume=false) {
  if(job) return;
  if(!target){expand("windows");await list();return;}
  const external=$("provider").value==="mcp";
  const text=input.value;
  if(!external && !resume && mode==="act" && !text){input.focus();return;}
  expand(null);
  const nonce=crypto.randomUUID();
  job=nonce;
  controls(true);
  report("Hedef doğrulanıyor…");
  try{
    const started=await invoke("start",{job:nonce,target,mode,external});
    if(job!==nonce) return;
    session=started.session;
    if(external) {
      $("code").value=started.pairing;
      $("pairing").hidden=false;
      report("MCP · Oturum açık");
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
    execute();
  }
};
window.onkeydown=e=>{if(e.key==="Escape"){expand(null);if(job)cancel();}};
