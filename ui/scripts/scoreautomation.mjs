// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later


// Run against an isolated devserver --demo instance with the Rock Kit.
//   node scripts/scoreautomation.mjs http://127.0.0.1:8317/
import {launchBrowser} from "./browser.mjs";
import assert from "node:assert/strict";
const browser=await launchBrowser({args:["--use-angle=swiftshader","--enable-unsafe-swiftshader"]});
try{
 const page=await browser.newPage({viewport:{width:1680,height:1090}});
 const errors=[];
 page.on("pageerror",e=>errors.push(e.message));
 await page.goto(process.argv[2]??"http://127.0.0.1:8317/");
 await page.waitForFunction(()=>window.taktloft?.ready && window.taktloft.view.allColumnsAt>0);
 await page.evaluate(()=>window.taktloft.dock.show("mixer"));
 // Tall enough for full strips.
 await page.waitForTimeout(300);
 await page.evaluate(()=>window.taktloft.dock.api.getPanel("mixer").group.api.setSize({height:640}));
 await page.locator('.mixer[data-view="full"]').waitFor();
 const drums=page.locator(".drum-bus");
 await drums.locator(".strip-fold").click();
 const children=page.locator(".drum-lane");
 await children.first().waitFor();
 assert.equal(await children.count(),await children.locator(".insert-rack").count());
 assert.ok(await children.last().evaluate(el=>el.nextElementSibling?.classList.contains("drum-bus")));
 const area=children.first().locator(".strip-name");
 await area.click({button:"right"});
 await page.locator("dialog.route-menu").waitFor();
 await page.keyboard.press("Escape");
 // A is the accent's key, Shift+A shows the curves (#962).
 await page.evaluate(()=>window.taktloft.app.actions.focusScore());
 await page.keyboard.press("a");
 await page.waitForTimeout(300);
 assert.equal(await page.locator(".score-curve").count(),0,"A leaves the notes in front");
 await page.keyboard.press("Control+z");
 await page.keyboard.press("Shift+A");
 const lane=page.locator(".score-curve").first();
 await lane.waitFor();
 const grid=page.locator(".au-resolution");
 await grid.selectOption("16");
 const aligned=async()=>page.waitForFunction(()=>{
   const v=window.taktloft.view;
   const ticks=[...document.querySelectorAll(".score-ruler .bar line")];
   const start=v.visibleColumns()[0];
   return ticks.length>2 && ticks.every((e,j)=>{
      const col=v.columns.get(start+j);
      if(!col?.beats.length)return false;
      const x=(v.columnX(start+j)+Math.min(...col.beats.map(b=>b.x))-v.x)*v.scale;
      return Math.abs(x-Number(e.getAttribute("x1")))<.01;
   });
 });
 await aligned();
 const b=await lane.boundingBox();
 const waitFor=async(target,index,value)=>page.waitForFunction(async({target,index,value})=>{
   const d=await window.taktloft.app.transport.automation();
   const l=d.lanes.find(l=>l.trackIndex===0 && l.target===target);
   return Math.abs(l?.points[index]?.value-value)<.00001
 },{target,index,value});
 await lane.click({position:{x:130,y:2}});
 await waitFor("trackVolume",0,10);
 await lane.click({position:{x:440,y:b.height-3}});
 await waitFor("trackVolume",1,-100);
 async function edit(text){
    await lane.locator("circle").first().click({button:"right"});
    const editor=page.locator(".value-editor input");
    await editor.fill(text);await editor.press("Enter");
 }
 await edit("-6,5");
 await waitFor("trackVolume",0,-6.5);
 await page.locator(".score-lane-select").first().selectOption("trackPan");
 await lane.click({position:{x:300,y:b.height/2}});
 await waitFor("trackPan",0,0);
 await edit("35 L");await waitFor("trackPan",0,-.35);
 await page.mouse.move(b.x+300,b.y+30);
 await page.keyboard.down("Control");
 await page.mouse.wheel(0,-230);
 await page.keyboard.up("Control");
 await page.waitForFunction(()=>window.taktloft.view.zoom>1.3);
 await aligned();
 await grid.selectOption("12");
 assert.match(await page.locator(".score-tools button").last().innerText(),/Shift\+A/);
 await page.keyboard.press("Shift+A");
 await lane.waitFor({state:"detached"});
 assert.deepEqual(errors,[]);
 console.log("Score, grid alignment, level, pan, point edits and drum strips passed");
}finally{await browser.close()}
