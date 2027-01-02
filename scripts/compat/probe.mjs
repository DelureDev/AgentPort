import {AgentPort,AgentPortError} from "./dist/index.js";
import {randomUUID} from "node:crypto";
import assert from "node:assert/strict";
const client=new AgentPort("Temporary compatibility probe",{profile:"compat-"+randomUUID()});
const team={stages:[[{name:"reader",instructions:"Review the text."}]]};
try {
 assert.equal((await client.getSession()).state,"signed-out");
 await assert.rejects(client.listModels(),e=>e.code==="reauth_required");
 try {await client.run("test",{model:"offline",maxContextBytes:1,team});throw Error("budget missing");}
 catch(e){
   assert.equal(e.code,"budget");
   assert.equal(e.data.reason,"context_limit");
   const id=e.data.runId;
   assert.equal((await client.getRun(id)).team.stages[0][0].name,"reader");
   await client.deleteRun(id);
 }
 if(process.argv[2]==="guard"){
   await assert.rejects(client.getActivity(),e=>e.code==="unsupported_activity");
   await assert.rejects(client.searchWeb("test"),e=>e.code==="unsupported_web_search");
   await assert.rejects(client.inspectImage({image:new Uint8Array([255,216,255]),text:"x"}),e=>e.code==="unsupported_vision");
   await assert.rejects(client.createAgentSession("test"),e=>e.code==="unsupported_agent_sessions");
 }
 assert.equal((await client.getSession()).state,"signed-out");
} finally { await client.close() }
