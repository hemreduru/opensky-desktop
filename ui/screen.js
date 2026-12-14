"use strict";
const isScreen=()=>$("provider").value==="computer";
let focusedStep=null, point={x:500,y:500}, version=0;
const labels={point:"İşaretle",click:"Tıkla",double_click:"Çift tıkla",key:"Kısayol",scroll:"Kaydır",type:"Metin ekle",done:"Sonuç"};
function clearScreen(){
  version++;
  focusedStep=null;
  $("windowFrame").removeAttribute("src");
  $("pointer").hidden=$("screen").hidden=$("stepDetails").hidden=$("perform").hidden=true;
  $("stepText").textContent="";
  $("stepName").textContent="";
}
function updateAction(){
  const choice=$("gesture").value;
  $("key").hidden=choice!=="key";
  $("prepare").textContent=choice==="type"?"Metni önizle":"Önizle";
}
function showPoint(x,y){
  point={x,y};
  $("pointer").style.left=x/10+"%";
  $("pointer").style.top=y/10+"%";
  $("pointer").hidden=false;
}
async function openScreen(nonce){
  clearScreen();
  const data=await invoke("screen_start",{job:nonce,target,mode});
  if(job!==nonce)return;
  phase="screen";
  $("screen").hidden=false;
  $("screenTitle").textContent=target.app+" · Önizleme";
  $("windowFrame").src=data;
  $("manual").hidden=mode==="guide";
  $("screenActions").hidden=false;
  $("screenPrivacy").hidden=false;
  $("planScreen").hidden=$("pairScreen").hidden=false;
  $("pick").disabled=false;
  $("gesture").value="click";
  point={x:500,y:500};
  updateAction();
  report("Yerel görüntü · "+(mode==="guide"?"İşaretlemek için seç":"İşlemi önizle"));
}
function showStep(step){
  focusedStep=step;
  phase="step";
  $("pick").disabled=false;
  $("correct").hidden=true;
  $("manual").hidden=mode==="guide";
  $("screenActions").hidden=false;
  $("stepDetails").hidden=false;
  const pointer=["click","double_click","point","scroll"].includes(step.action);
  if(pointer)showPoint(step.x,step.y);else $("pointer").hidden=true;
  const keyName=Array.from($("key").options).find(o=>o.value===step.key)?.textContent;
  let detail=labels[step.action];
  if(step.action==="type")detail+=" · “"+step.text+"”";
  if(step.action==="key")detail+=" · "+(keyName||step.key);
  if(step.action==="scroll")detail+=" · "+Math.abs(step.lines)+(step.lines>0?" aşağı":" yukarı");
  $("stepName").textContent=detail;
  $("stepText").textContent=step.description;
  $("pairScreen").hidden=true;
  $("perform").hidden=mode!=="act"||["point","done"].includes(step.action);
  report($("perform").hidden?"Göster · Giriş yapılmadı":"Tek adım · Onay bekliyor");
}
async function prepare(){
  if(!job || phase==="thinking" || phase==="performing")return;
  const nonce=job, rev=++version;
  const choice=$("gesture").value;
  const action=mode==="guide"?"point":(["up","down"].includes(choice)?"scroll":choice);
  const step={action,...point,text:action==="type"?input.value:"",key:action==="key"?$("key").value:"",
    lines:action==="scroll"?(choice==="down"?3:-3):0,description:"Yerel seçim · "+target.app};
  if(action==="type"&&!step.text.trim()){report("Yazılacak metni gir",true);input.focus();return;}
  $("perform").hidden=true;
  try{
    const preview=await invoke("screen_manual",{job:nonce,step});
    if(job===nonce&&rev===version)showStep(preview);
  }catch(e){if(job===nonce)report(explain(e),true);}
}
$("pick").onclick=e=>{
  const r=$("windowFrame").getBoundingClientRect();
  const scale=s=>Math.min(1000,Math.max(0,Math.round(s*1000)));
  const x=e.detail?scale((e.clientX-r.left)/r.width):500;
  const y=e.detail?scale((e.clientY-r.top)/r.height):500;
  showPoint(x,y);
  prepare();
};
$("prepare").onclick=prepare;
$("gesture").onchange=()=>{
  updateAction();
  $("stepDetails").hidden=$("perform").hidden=true;
};
$("key").onchange=()=>{$("stepDetails").hidden=$("perform").hidden=true;};
$("planScreen").onclick=async()=>{
  if(!input.value.trim()){report("Codex için bir komut yaz");input.focus();return;}
  const nonce=job, rev=++version;
  phase="thinking";
  lastTask=input.value;
  input.value="";
  fit();
  $("pick").disabled=true;
  $("stepDetails").hidden=$("manual").hidden=$("screenActions").hidden=true;
  $("correct").hidden=false;
  report("Codex · Pencere inceleniyor…");
  try{
    const step=await invoke("screen_plan",{job:nonce,task:lastTask});
    if(job===nonce&&version===rev)showStep(step);
  }catch(e){
    if(job!==nonce)return;
    await cancel();
    if(!input.value){input.value=lastTask;fit();}
    report(explain(e),true);
  }
};
$("perform").onclick=async()=>{
  if(mode!=="act"||!job||!focusedStep||phase!=="step")return;
  const nonce=job, step=focusedStep;
  phase="performing";
  $("screenActions").hidden=$("manual").hidden=true;
  $("pick").disabled=true;
  $("retake").disabled=true;
  report("İşlem uygulanıyor…");
  try{
    await invoke("screen_approve",{job:nonce,step});
    if(job!==nonce)return;
    await cancel();
    report("Adım gönderildi · Sonucu kontrol et");
  }catch(e){
    if(job!==nonce)return;
    await cancel();
    report(explain(e),true);
  }finally{$("retake").disabled=false;}
};
$("retake").onclick=async()=>{
  if(job)await cancel();
  await execute();
};
$("pairScreen").onclick=async()=>{
  if(!job || phase!=="screen")return;
  const nonce=job;
  phase="pairing";
  $("pick").disabled=true;
  $("screenActions").hidden=$("manual").hidden=$("screenPrivacy").hidden=true;
  try{
    const code=await invoke("screen_pair",{job:nonce});
    if(job!==nonce)return;
    $("pairNote").textContent="Bu kodla ajan yalnızca bu kareyi görebilir ve tek bir öneri sunabilir.";
    $("code").value=code;
    $("pairing").hidden=false;
    report("MCP · Öneri bekleniyor");
  }catch(e){
    if(job!==nonce)return;
    await cancel();
    report(explain(e),true);
  }
};
listen("window_suggestion",({payload:[nonce,step]})=>{
  if(job!==nonce||phase!=="pairing")return;
  $("pairing").hidden=true;
  $("code").value="";
  showStep(step);
  $("pick").disabled=true;
  $("planScreen").hidden=$("manual").hidden=true;
});
$("provider").onchange().then(async()=>{
  if(await invoke("panel_ready")){
    const samples=[],gates=[];
    for(let i=0;i<100;i++){
      await invoke("arm_probe");
      const at=performance.now(), wall=Date.now();
      const revoked=await invoke("stop");
      gates.push(revoked-wall);
      samples.push(performance.now()-at);
    }
    samples.sort((a,b)=>a-b);
    gates.sort((a,b)=>a-b);
    await invoke("smoke_result",{p95:samples[94],gate:gates[94],samples:samples.length});
  }
});
