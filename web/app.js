"use strict";
const secret=location.hash.slice(1);
history.replaceState(null,"",location.pathname);
const message=document.getElementById("message");
const refresh=document.getElementById("refresh");
let loginTimer;
const checkTimers={};
const metadata={github:["GH","GitHub","Source control and pull requests"],supabase:["SB","Supabase","Database, auth and backend"],vercel:["▲","Vercel","Preview and deployment"]};
const element=(tag,text,cls)=>{const node=document.createElement(tag);if(text!==undefined)node.textContent=text;if(cls)node.className=cls;return node};
function render(data){
 const d=data.inventory;
 document.getElementById("device").textContent=d.os+" · "+d.arch;
 document.getElementById("core").textContent=d.tools.filter(x=>x.profile==="core"&&x.status==="found").length+" / "+d.tools.filter(x=>x.profile==="core").length+" found";
 document.getElementById("count").textContent=d.tools.length+" tools";
 const tbody=document.getElementById("tools");tbody.replaceChildren();
 for(const t of d.tools){const row=element("tr");for(const [i,value] of [t.command,t.profile,t.status,t.version||"—"].entries()){row.append(element("td",value,i===2&&t.status!=="found"?"missing":""))}tbody.append(row)}
 const cards=document.getElementById("providers");cards.replaceChildren();
 for(const p of data.connections){
  const [icon,name,desc]=metadata[p.id];const card=element("article",undefined,"card");
  const head=element("div",undefined,"card-head");head.append(element("span",icon,"provider-icon"),element("span",name,"provider-name"));card.append(head);
  const prior=p.state==="previously-verified";card.append(element("div",prior?"Previously verified":"Not verified",prior?"tag good":"tag"));
  card.append(element("p",prior?(p.identity?"Last verified as "+p.identity+". Recheck in the terminal.":"Previous access verified. Recheck in the terminal."):desc+". Connect in your device terminal."));
  const command=prior?"jarforge verify "+p.id:"jarforge connect "+p.id;card.append(element("code",command,"cmd"));
  const actions=element("div",undefined,"actions");const copy=element("button","Copy command");copy.type="button";
  copy.addEventListener("click",async()=>{try{await navigator.clipboard.writeText(command);copy.textContent="Copied";}catch{message.textContent="Select the command above and copy it manually."}});actions.append(copy);
  const signup=element("a","Official signup");signup.href=p.signup;signup.target="_blank";signup.rel="noopener noreferrer";actions.append(signup);card.append(actions);const verifyPanel=element("div",undefined,"browser-login");verifyPanel.id="verify-"+p.id;verifyPanel.dataset.profile=p.profile_present?"yes":"no";card.append(verifyPanel);if(p.id==="github"){const panel=element("div",undefined,"browser-login");panel.id="github-browser-login";panel.dataset.verified=prior?"yes":"no";card.append(panel)}cards.append(card);
 }
 const panel=document.getElementById("workspaces");panel.replaceChildren();
 const workspaces=data.workspaces||{state:"unavailable",items:[]};
 document.getElementById("workspace-count").textContent=workspaces.items.length+" registered";
 if(workspaces.state!=="ok"){panel.append(element("p","Registry unavailable. Check the private workspace configuration directory."))}
 else if(workspaces.items.length===0){panel.append(element("p","Choose an existing GitHub repository on this device. Jarforge only records the mapping; it never changes the repository."));panel.append(element("code","jarforge workspace add <name> <absolute-repo-path>","cmd"))}
 else for(const w of workspaces.items){const line=element("div",undefined,"workspace-row");const info=element("div");info.append(element("strong",w.name),element("small",w.repository+" · "+w.path));line.append(info,element("span",w.path_available?"Path available":"Path unavailable",w.path_available?"tag good":"tag"));panel.append(line)}
 message.textContent="Local inventory checked. GitHub supports a fresh-profile browser sign-in preview; Supabase and Vercel use native terminal commands. Previously verified is not a live session check.";
 renderLogin(data.github_login||{state:"idle"});
 for(const provider of data.connections)renderCheck(provider.id,(data.checks||{})[provider.id]||{state:"idle"});
}
function renderCheck(provider,state){
 clearTimeout(checkTimers[provider]);
 const panel=document.getElementById("verify-"+provider);if(!panel)return;panel.replaceChildren();
 if(panel.dataset.profile!=="yes"&&state.state==="idle"){panel.hidden=true;return}panel.hidden=false;
 if(state.state==="pending"){panel.append(element("p","Checking account access…"));checkTimers[provider]=setTimeout(()=>checkAction(provider,false),1000);return}
 if(state.state==="verified")panel.append(element("p","Read-only access verified in this session.","login-good"));
 if(state.state==="failed")panel.append(element("p","Verification failed. Reconnect in your terminal."));
 const button=element("button","Verify account");button.type="button";
 button.addEventListener("click",()=>{button.disabled=true;checkAction(provider,true)});panel.append(button);
}
async function checkAction(provider,start){
 clearTimeout(checkTimers[provider]);
 try{
  const res=await fetch("/api/verify/"+provider,{method:start?"POST":"GET",headers:{"X-Jarforge-Session":secret},cache:"no-store"});
  const result=await res.json();
  if(!res.ok){message.textContent=result.error==="no-profile"?"Connect this account in your device terminal first.":"Cannot recheck this profile yet. A native operation may be active.";renderCheck(provider,{state:"idle"});return}
  renderCheck(provider,result);
  if(!start&&["verified","failed"].includes(result.state))await load(false);
 }catch{message.textContent="Unable to check this private account profile. Reopen setup.";renderCheck(provider,{state:"idle"})}
}
const loginMessages={
 "busy":"Another profile operation is active. Wait and try again.",
 "existing-profile":"This profile already contains files. Use the terminal connect or verify command to avoid replacing credentials.",
 "rate-limited":"Wait a moment before trying again.",
 "profile-unavailable":"The private profile is unavailable. Check terminal setup.",
 "cli-unavailable":"GitHub CLI is unavailable. Check the tool inventory.",
 "not-cancellable":"The authorization is no longer pending. Refresh its status."
};
function renderLogin(state){
 clearTimeout(loginTimer);
 const box=document.getElementById("github-browser-login");if(!box)return;box.replaceChildren();
 const active=["starting","awaiting-user","verifying"].includes(state.state);
 if(state.state==="awaiting-user" && state.url==="https://github.com/login/device" && /^[A-Z0-9]{4}-[A-Z0-9]{4}$/.test(state.code||"")){
  box.append(element("p","Enter this one-time code at GitHub. Verify the requested account and permissions yourself."));
  box.append(element("code",state.code,"cmd"));
  const link=element("a","Open official GitHub sign-in","button");link.href=state.url;link.target="_blank";link.rel="noopener noreferrer";box.append(link);
 }else if(active){box.append(element("p",state.state==="verifying"?"Checking read-only access…":"Waiting for the official GitHub device code…"))}
 else if(state.state==="verified"){box.append(element("p","Read-only GitHub access verified.","login-good"))}
 else {
  if(["failed","expired","cancelled"].includes(state.state))box.append(element("p","Sign-in "+state.state+". Check your terminal if the profile now contains files."));
  if(box.dataset.verified==="yes"){box.append(element("p","Use the terminal verify command to recheck this existing profile."));return}
  const button=element("button","Start GitHub browser sign-in");button.type="button";
  button.addEventListener("click",()=>{if(confirm("Start GitHub CLI sign-in in a new private Jarforge profile? GitHub CLI may request broad account access. Complete the official consent step yourself.")){button.disabled=true;loginAction("start")}});
  box.append(button);
 }
 if(active&&state.state!=="verifying"){const cancel=element("button","Cancel pending sign-in");cancel.type="button";cancel.addEventListener("click",()=>loginAction("cancel"));box.append(cancel)}
 if(active)loginTimer=setTimeout(()=>loginAction("status"),1500);
}
async function loginAction(action){
 clearTimeout(loginTimer);
 try{
  const url="/api/login/github"+(action==="status"?"":"/"+action);
  const response=await fetch(url,{method:action==="status"?"GET":"POST",headers:{"X-Jarforge-Session":secret},cache:"no-store"});
  const state=await response.json();
  if(!response.ok){message.textContent=loginMessages[state.error]||"Unable to continue GitHub sign-in. Use your terminal.";await loginActionStatusOnly();return}
  renderLogin(state);
  if(state.state==="verified")await load(false);
 }catch{message.textContent="GitHub sign-in check failed. Reopen the private setup URL or use the terminal."}
}
async function loginActionStatusOnly(){
 try{const res=await fetch("/api/login/github",{headers:{"X-Jarforge-Session":secret},cache:"no-store"});if(res.ok)renderLogin(await res.json())}catch{}
}
async function load(force=false){
 if(!/^[0-9a-f]{64}$/.test(secret)){message.textContent="Setup link is missing or expired. Run jarforge setup again and use the printed temporary URL.";refresh.disabled=true;return}
 refresh.disabled=true;
 try{
  const res=await fetch(force?"/api/refresh":"/api/status",{method:force?"POST":"GET",headers:{"X-Jarforge-Session":secret},cache:"no-store"});
  if(!res.ok)throw new Error("Setup request failed ("+res.status+")");
  render(await res.json());
 }catch(e){message.textContent="Unable to check setup. "+e.message+". Reopen the terminal link if the session expired."}
 finally{refresh.disabled=false}
}
refresh.addEventListener("click",()=>load(true));load();
