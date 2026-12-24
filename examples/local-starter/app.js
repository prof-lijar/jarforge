"use strict";
async function load(){
 const status=document.getElementById("health");
 try{
  const [health,tasks]=await Promise.all([fetch("/api/health"),fetch("/api/tasks")]);
  if(!health.ok||!tasks.ok)throw new Error("API error");
  const data=await health.json(),rows=await tasks.json();
  status.textContent=data.status==="ok"?"Local API connected":"Local API unavailable";
  const list=document.getElementById("tasks");list.replaceChildren();
  for(const task of rows.tasks){const item=document.createElement("li");item.textContent=(task.done?"✓ ":"○ ")+task.title;if(task.done)item.className="done";list.append(item)}
 }catch{status.textContent="Could not reach local API"}
}
load();
