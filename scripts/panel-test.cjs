// Playwright test of the actual panel with synthetic IPC and a fake target.
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const path = require("node:path");
const { pathToFileURL } = require("node:url");

(async () => {
  const browser = await chromium.launch({executablePath:process.env.CHROME_PATH||undefined});
  try {
    const page=await browser.newPage({viewport:{width:496,height:850},deviceScaleFactor:2,colorScheme:"light"});
    const errors=[];
    page.on("pageerror",err=>errors.push(err.message));
    page.setDefaultTimeout(4000);
    await page.addInitScript(()=>{
      window.calls=[];
      window.handlers={};
      const canvas=document.createElement("canvas");
      canvas.width=900;canvas.height=420;
      const ctx=canvas.getContext("2d");
      ctx.fillStyle="#f1f5ff";ctx.fillRect(0,0,900,420);
      ctx.fillStyle="#dbe4fa";ctx.fillRect(0,0,900,63);
      ctx.fillStyle="#304266";ctx.font="500 23px Segoe UI";ctx.fillText("‹    ›      ↻        |      Takvim   /   Aralık",28,40);
      ctx.font="600 36px Segoe UI";ctx.fillText("Bu hafta",48,146);
      ctx.fillStyle="#2458cd";ctx.beginPath();ctx.roundRect(646,100,202,64,16);ctx.fill();
      ctx.fillStyle="white";ctx.font="500 23px Segoe UI";ctx.fillText("+    Yeni etkinlik",667,140);
      for(let i=0;i<5;i++){
        ctx.fillStyle="white";ctx.fillRect(48+i*162,200,150,185);
        ctx.fillStyle="#395071";ctx.fillText((14+i)+"  "+["Pzt","Sal","Çar","Per","Cum"][i],68+i*162,245);
        ctx.fillStyle=["#d9e3ff","#dcf3ec","#f6e5d6","#d9e3ff","#dcf3ec"][i];ctx.fillRect(60+i*162,270+i%2*33,126,60);
      }
      window.__TAURI__={
        core:{invoke:async(cmd,args)=>{
          window.calls.push(cmd);
          if(cmd==="material")return true;
          if(cmd==="windows"||cmd==="targets")return [{app:"Chrome",title:"Takvim · Aralık",id:"fake"}];
          if(cmd==="screen_start")return canvas.toDataURL();
          if(cmd==="screen_manual")return args.step;
          if(cmd==="screen_pair")return "test";
          if(cmd==="screen_plan")return {action:document.getElementById("guide").getAttribute("aria-pressed")==="true"?"point":"click",x:822,y:310,description:"Yeni etkinlik düğmesi sağ üstte."};
          if(cmd==="start")return {session:"demo"};
          if(cmd==="mic_finish"){
            window.handlers.transcript({payload:[args.id,{Ok:"Türkçe devam et"}]});
          }
        }},
        event:{listen:async(name,cb)=>window.handlers[name]=cb},
        window:{getCurrentWindow:()=>({})}
      };
    });
    await page.goto(pathToFileURL(path.resolve(__dirname,"../ui/index.html")).href);
    const click=id=>page.locator("#"+id).click();
    const hidden=id=>page.locator("#"+id).isHidden();
    await page.waitForFunction(()=>window.calls.includes("panel_ready"));
    assert.deepEqual(errors,[]);
    await click("choose"); await click("list button");
    await page.fill("#prompt","Yeni etkinliği nereden eklerim?");
    await click("submit");
    await page.focus("#prompt");
    for(let i=0;i<20;i++){
      const tone=i%2?"light":"dark";
      await page.emulateMedia({colorScheme:tone});
      await page.waitForFunction(t=>document.documentElement.dataset.tone===t,tone);
      assert.equal(await page.inputValue("#prompt"),"Yeni etkinliği nereden eklerim?");
      assert.equal(await page.evaluate(()=>document.activeElement.id),"prompt");
      assert.equal(await hidden("screen"),false);
    }
    await click("pick");
    assert(await hidden("perform"));
    assert(!(await page.evaluate(()=>calls.includes("screen_plan"))));
    await click("planScreen");
    assert(await hidden("perform"));
    assert(!(await page.evaluate(()=>calls.includes("screen_approve"))));
    const shot=async theme=>{
      await page.emulateMedia({colorScheme:theme});
      await page.waitForFunction(t=>document.documentElement.dataset.tone===t,theme);
      if(process.env.OPENSKY_PREVIEWS){
        await page.mouse.move(1,1);
        await page.waitForTimeout(300);
        await page.locator("#panel").screenshot({path:path.join(process.env.OPENSKY_PREVIEWS,"panel-"+theme+".png"),omitBackground:true});
      }
    };
    await page.addStyleTag({content:"body {background:linear-gradient(124deg,#648ae0,#c6d2fb 55%,#9885ed)}"});
    await shot("light");
    await click("stop");await click("act");await click("submit");await click("pick");
    assert.equal(await hidden("perform"),false);
    await shot("dark");
    await click("perform");
    assert.equal(await page.evaluate(()=>calls.filter(s=>s==="screen_approve").length),1);
    await click("submit");await click("pairScreen");
    await page.evaluate(()=>handlers.window_suggestion({payload:[job,{action:"scroll",x:500,y:500,lines:2,description:"İlerle"}]}));
    assert.equal(await hidden("perform"),false);
    assert(await hidden("manual"));
    await page.keyboard.press("Escape");
    assert(await hidden("screen"));
    assert.equal(await page.evaluate(()=>calls.filter(s=>s==="screen_approve").length),1);
    await click("submit");
    const mic=page.locator("#mic");
    await mic.focus();
    await page.keyboard.down("Space");
    await page.waitForFunction(()=>calls.includes("mic_begin"));
    await page.keyboard.up("Space");
    await page.waitForFunction(()=>document.getElementById("prompt").value.includes("Türkçe devam et"));
    assert(await hidden("screen"));
    assert.equal(await page.evaluate(()=>calls.filter(s=>s==="screen_approve").length),1);
    await mic.focus();
    await page.keyboard.down("Space");
    await page.waitForFunction(()=>calls.filter(s=>s==="mic_begin").length===2);
    await page.keyboard.press("Escape");
    await page.keyboard.up("Space");
    assert.equal(await page.evaluate(()=>calls.filter(s=>s==="mic_finish").length),1);
    await click("settings");await click("glass");
    await page.waitForFunction(()=>document.documentElement.dataset.glass==="false");
    assert.equal(await page.evaluate(()=>Array.from(document.querySelectorAll("button")).filter(b=>!b.hidden&&b.offsetWidth>0&&!b.textContent.trim()&&!b.getAttribute("aria-label")).length),0);
    await page.setViewportSize({width:348,height:800});
    assert(await page.evaluate(()=>document.querySelector("#panel").scrollWidth<=348));
    await page.setViewportSize({width:496,height:850});
    await page.selectOption("#provider","local");
    await click("settings");
    await click("choose");await click("list button");
    await page.fill("#prompt","İş, güç, çiçek · İstanbul");
    await page.keyboard.press("Enter");
    await page.waitForFunction(()=>calls.includes("local_action"));
    assert.deepEqual(errors,[]);
    console.log("20 theme flips with focus, text and task, Guide, approval, MCP cancellation, labels, solid mode and Turkish keyboard input passed");
  } finally {await browser.close();}
})().catch(err=>{console.error(err);process.exitCode=1;});
