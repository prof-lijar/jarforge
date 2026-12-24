"use strict";
const secret=location.hash.slice(1);
history.replaceState(null,"",location.pathname);
const message=document.getElementById("message");
const refresh=document.getElementById("refresh");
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
  const signup=element("a","Official signup");signup.href=p.signup;signup.target="_blank";signup.rel="noopener noreferrer";actions.append(signup);card.append(actions);cards.append(card);
 }
 message.textContent="Local inventory checked. Run a provider's command in your terminal, complete its official browser login, then refresh here. Previously verified is not a live session check.";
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
