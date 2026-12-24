import {createServer} from "node:http";
import {readFile} from "node:fs/promises";
import {pathToFileURL} from "node:url";

const assets=new Map([
  ["/",["index.html","text/html; charset=utf-8"]],
  ["/style.css",["style.css","text/css; charset=utf-8"]],
  ["/app.js",["app.js","application/javascript; charset=utf-8"]],
]);
const tasks=[{title:"Design the agent workflow",done:true},{title:"Verify the API",done:false},{title:"Review the release",done:false}];
export function createApp() {
  return createServer(async (req,res)=>{
    const reply=(status,type,body)=>{
      res.writeHead(status,{
        "Content-Type":type,"Cache-Control":"no-store","X-Content-Type-Options":"nosniff",
        "Content-Security-Policy":"default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'",
        "Referrer-Policy":"no-referrer",
      });res.end(body);
    };
    if(req.method!=="GET"){reply(405,"text/plain; charset=utf-8","Method not allowed");return}
    const path=req.url;
    if(path==="/api/health"){reply(200,"application/json",JSON.stringify({status:"ok",service:"jarforge-local-starter"}));return}
    if(path==="/api/tasks"){reply(200,"application/json",JSON.stringify({tasks}));return}
    if(assets.has(path)){
      const [file,type]=assets.get(path);
      try{reply(200,type,await readFile(new URL(file,import.meta.url)))}catch{reply(500,"text/plain","Asset unavailable")}
      return;
    }
    reply(404,"text/plain; charset=utf-8","Not found");
  });
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href){
  const port=Number(process.env.PORT||3100);
  if(!Number.isInteger(port)||port<0||port>65535)throw new Error("Invalid local port");
  const server=createApp();
  server.listen(port,"127.0.0.1",()=>console.log("Starter: http://127.0.0.1:"+server.address().port));
}
