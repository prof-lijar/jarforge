import {test} from "node:test";
import assert from "node:assert/strict";
import {once} from "node:events";
import {createApp} from "./server.mjs";
test("local frontend, health endpoint, tasks and rejection paths",async()=>{
 const server=createApp();server.listen(0,"127.0.0.1");await once(server,"listening");
 const address=server.address();
 try{
  assert.equal(address.address,"127.0.0.1");
  const root="http://127.0.0.1:"+address.port;
  const index=await fetch(root+"/");assert.equal(index.status,200);assert.match(await index.text(),/A small app. A real build./);
  const js=await fetch(root+"/app.js");assert.equal(js.status,200);assert.match(js.headers.get("content-security-policy"),/frame-ancestors 'none'/);assert.match(await js.text(),/api\/health/);
  const health=await fetch(root+"/api/health");assert.deepEqual(await health.json(),{status:"ok",service:"jarforge-local-starter"});
  const tasks=await fetch(root+"/api/tasks");assert.equal((await tasks.json()).tasks.length,3);
  assert.equal((await fetch(root+"/api/unknown")).status,404);
  assert.equal((await fetch(root+"/api/tasks",{method:"POST"})).status,405);
 }finally{server.close();await once(server,"close")}
});
