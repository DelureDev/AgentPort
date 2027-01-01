// Offline default. See README before --live. No browser is opened here.
import {AgentPort} from '@agentport/connector';
import {open, readFile, writeFile, access} from 'node:fs/promises';
import {randomUUID} from 'node:crypto';
import {createInterface} from 'node:readline/promises';
import assert from 'node:assert/strict';
const APP='AgentPortSessionsExample', IDENTITY='synthetic-catalog-v1';
const escape = s => s.replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const terminalText = text => text.replace(/[\x00-\x1f\x7f-\x9f]/g, '�');
async function readImage(path) {
  const file = await open(path, 'r');
  try {
    const info = await file.stat();
    if (!info.isFile() || !info.size || info.size > 2 * 1024 * 1024) throw Error('Invalid image size');
    const data = Buffer.alloc(info.size);
    let offset = 0;
    while (offset < data.length) {
      const {bytesRead} = await file.read(data, offset, data.length - offset, offset);
      if (!bytesRead) throw Error('Image changed during read');
      offset += bytesRead;
    }
    if ((await file.stat()).size !== data.length) throw Error('Image changed during read');
    return data;
  } finally {
    await file.close();
  }
}
function inlineCitations(result) {
  let cursor=0, output='';
  for (const c of [...(result.citations ?? [])].sort((a,b)=>a.startIndex-b.startIndex)) {
    if (!Number.isInteger(c.startIndex)||!Number.isInteger(c.endIndex)||c.startIndex<cursor||c.endIndex<=c.startIndex||c.endIndex>result.text.length) continue;
    try {const url=new URL(c.url); if (!['https:','http:'].includes(url.protocol)||/[\x00-\x1f]/.test(c.url)) continue;} catch {continue;}
    output+=escape(result.text.slice(cursor,c.startIndex))+`<a href="${escape(c.url)}" rel="noreferrer">${escape(result.text.slice(c.startIndex,c.endIndex))}</a>`;
    cursor=c.endIndex;
  }
  return output+escape(result.text.slice(cursor));
}
const readCatalog=()=>({item:'synthetic-pencil',stock:17});
async function run(client,image,model,state,file) {
  client.registerTool('read_catalog','Read fixed synthetic catalog stock',{type:'object',properties:{},additionalProperties:false},readCatalog);
  client.onApproval(p=>p.name==='local.read_catalog'&&Object.keys(p.arguments).length===0);
  await client.configure({permissions:{'local.read_catalog':'ask'}});
  const visual=await client.inspectImage({image,text:'Describe this explicitly selected image.',model});
  const research=await client.searchWeb('Find the public Python documentation for dictionaries.',{model,webSearch:'required'});
  console.log(terminalText(inlineCitations(research)));
  const session=await client.createAgentSession('Synthetic catalog',{model,persist:true,allowedTools:['local.read_catalog']});
  Object.assign(state,{sessionId:session.sessionId,turnId:randomUUID()});
  if(file) await writeFile(file,JSON.stringify(state),{flag:'wx'}); // Save before submission; never blindly repeat.
  const result=await client.sendAgentTurn(session.sessionId,state.turnId,session.revision,'Read catalog stock and explain it alongside the observations.',{observations:[visual.text,research.text],webSearch:'required',toolIdentity:IDENTITY,maxToolCalls:8,maxToolRounds:4,maxTokens:12000});
  console.log(terminalText(inlineCitations(result)));
  await client.closeAgentSession(session.sessionId);
}
const fixture={
  registerTool(name,desc,schema,handler){this.handler=handler;}, onApproval(handler){this.approve=handler;},
  async configure(config){assert.deepEqual(config,{permissions:{'local.read_catalog':'ask'}});},
  async inspectImage(){return {text:'Synthetic screenshot observation: pencil selected.'};},
  async searchWeb(text,options){assert.equal(options.webSearch,'required');return {text:'Python <docs>',citations:[{url:'https://docs.python.org/3/library/stdtypes.html',startIndex:7,endIndex:13}]};},
  async createAgentSession(name,options){assert.equal(options.persist,true);assert.deepEqual(options.allowedTools,['local.read_catalog']);return {sessionId:'fixture-session',revision:0};},
  async sendAgentTurn(sid,tid,revision,text,options){assert.equal(options.observations.length,2);assert.equal(options.toolIdentity,IDENTITY);assert.equal(this.handler({}).stock,17);assert.ok(this.approve({name:'local.read_catalog',arguments:{}}));assert.ok(!this.approve({name:'local.delete_catalog',arguments:{}}));return {text:'Synthetic catalog: 17 pencils.',citations:[]};},
  async closeAgentSession(){}
};
async function main(){
  const args=process.argv.slice(2), flags=new Set(['--live','--reopen']);
  const allowed=new Set([...flags,'--profile','--model','--image','--state']); const options={};
  for(let i=0;i<args.length;i++){if(!allowed.has(args[i])) throw Error('Unknown option');const key=args[i].slice(2);options[key]=flags.has(args[i])?true:args[++i];if(options[key]===undefined) throw Error('Missing option value');}
  if(!options.live){
    console.log('OFFLINE fixture: no login, Core process or inference.');
    const sdk=new AgentPort(APP);try{await assert.rejects(sdk.inspectImage({image:Buffer.from('GIF89a'),text:'invalid fixture'}),{code:'invalid_params'});}finally{await sdk.close();}
    assert.equal(terminalText('\x1b]0;title\x07\x9b'),'�]0;title��');
    await run(fixture,Buffer.from('synthetic fixture'),'fixture',{});
    assert.ok(inlineCitations(await fixture.searchWeb('',{webSearch:'required'})).includes('&lt;docs&gt;</a>'));
    assert.equal(inlineCitations({text:'<unsafe>',citations:[{url:'javascript:alert(1)',startIndex:0,endIndex:8}]}),'&lt;unsafe&gt;');return;
  }
  if(!options.profile||(!options.reopen&&(!options.model||!options.image))) throw Error('--live needs --profile and, for new work, --model and --image');
  console.log(`LIVE: uses existing sign-in for app ${APP}. Sends selected image, prompts, observations and synthetic tool output. At least three model operations plus tool follow-ups; hosted search and extra credits may consume plan allowance. Reopen only inspects local state. No login or retries.`);
  if(!process.stdin.isTTY){console.log('Declined. No SDK requests made.');return;}
  const terminal=createInterface({input:process.stdin,output:process.stdout});let yes;try{yes=await terminal.question('Type LIVE to continue: ');}finally{terminal.close();}if(yes!=='LIVE') return;
  const client=new AgentPort(APP,{profile:options.profile}),file=options.state??'agentport-session-state.json';
  try{
    if((await client.getSession()).state!=='connected') throw Error('Sign in separately with this exact app/profile first.');
    if(options.reopen){const saved=JSON.parse(await readFile(file,'utf8'));if(saved.app!==APP||saved.profile!==options.profile) throw Error('State/profile mismatch');const session=await client.openAgentSession(saved.sessionId),turn=await client.getAgentTurn(saved.sessionId,saved.turnId);console.log('Reopened revision:',session.revision,'turn status:',turn.status);console.log('Inspect recovery instructions before explicit resume; no turn was resubmitted.');}
    else{try{await access(file);throw Error('State exists; use --reopen or choose another state file.');}catch(e){if(e.code!=='ENOENT')throw e;}const image=await readImage(options.image);await run(client,image,options.model,{app:APP,profile:options.profile},file);}
  }finally{await client.close();}
}
main().catch(error=>{console.error(error.code??'Example failed; inspect local state before recovery.');process.exitCode=1;});
