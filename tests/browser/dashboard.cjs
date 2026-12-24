const {chromium} = require("playwright");
const assert = require("node:assert/strict");
const {spawn, execFileSync} = require("node:child_process");
const {mkdtempSync, mkdirSync, writeFileSync, rmSync} = require("node:fs");
const {tmpdir} = require("node:os");
const path = require("node:path");
const readline = require("node:readline");

async function main() {
  const temp = mkdtempSync(path.join(tmpdir(), "jarforge-browser-"));
  const fixturePath = path.join(temp, "bin");
  const repo = path.join(temp, "demo-project");
  const binary = path.resolve(process.env.JARFORGE_BIN || "../../target/release/jarforge");
  const env = {...process.env, HOME: temp, XDG_DATA_HOME: path.join(temp,"data"), XDG_CONFIG_HOME: path.join(temp,"config")};
  const tools = {git:"2.50.0",gh:"2.108.0",supabase:"3.8.0",vercel:"69.10.0",node:"24.24.0",npm:"11.21.3",python3:"3.13.0",curl:"8.14.0",jq:"1.7",tar:"1.35",unzip:"6.0"};
  let child, browser, secretURL;
  try {
    mkdirSync(fixturePath); mkdirSync(repo);
    // A real but disposable Git repository; no cloud calls are made.
    execFileSync("git", ["init","-q",repo],{env,stdio:"ignore"});
    execFileSync("git", ["-C",repo,"remote","add","origin","https://github.com/example/demo-project.git"],{env,stdio:"ignore"});
    execFileSync(binary, ["workspace","add","demo",repo],{env,stdio:"ignore"});
    for (const [name, version] of Object.entries(tools)) {
      writeFileSync(path.join(fixturePath,name), '#!/bin/sh\nprintf "%s\\n" "'+name+' '+version+'"\n',{mode:0o755});
    }
    writeFileSync(path.join(fixturePath,"gh"), `#!/bin/sh
[ -z "$GH_TOKEN" ] || exit 90
case "$1" in
--version) printf 'gh version 2.108.0\n';;
auth) [ "$GH_PROMPT_DISABLED" = 1 ] || exit 91
printf '%s\n' 'private-provider-output=fixture-secret' >&2
printf '%s\n' '! First copy your one-time code: ABCD-1234' >&2
printf '%s\n' 'Open this URL to continue in your web browser: https://github.com/login/device' >&2
/bin/sleep 4;;
api) printf 'fixture-user\n';;
*) exit 92;;
esac
`,{mode:0o755});
    child = spawn(binary, ["setup"], {env:{...env,PATH:fixturePath,GH_TOKEN:"never-show-fixture-secret"},stdio:["ignore","pipe","ignore"]});
    const lines = readline.createInterface({input:child.stdout});
    secretURL = await new Promise((resolve,reject)=>{
      const timer=setTimeout(()=>reject(new Error("Setup did not start")),10000);
      lines.once("line",line=>{clearTimeout(timer);resolve(line.replace(/^Jarforge setup: /,""))});
      child.once("error",()=>{clearTimeout(timer);reject(new Error("Setup failed"))});
      child.once("exit",()=>{clearTimeout(timer);reject(new Error("Setup exited"))});
    });
    assert.match(secretURL,/^http:\/\/127\.0\.0\.1:\d+\/#([a-f0-9]{64})$/);
    const origin=new URL(secretURL).origin;
    browser=await chromium.launch({headless:true,...(process.env.CHROME_BIN?{executablePath:process.env.CHROME_BIN}:{})});
    const desktop=await browser.newContext({viewport:{width:1400,height:1000}});
    const page=await desktop.newPage();
    await page.goto(secretURL);
    await page.getByText("11 / 11 found",{exact:true}).waitFor();
    await page.getByText("example/demo-project",{exact:false}).waitFor();
    assert.equal(await page.getByText("Not verified",{exact:true}).count(),3);
    assert.equal(await page.getByRole("button",{name:"Copy command",exact:true}).count(),3);
    assert.equal(new URL(page.url()).hash,"");
    assert.equal(await page.locator("a").filter({hasText:"Official signup"}).count(),3);
    const api=page.waitForResponse(r=>r.url()===origin+"/api/refresh" && r.status()===200);
    await page.getByRole("button",{name:"Refresh",exact:true}).click(); await api;
    await page.getByRole("button",{name:"Refresh",exact:true}).waitFor({state:"visible"});
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>window.innerWidth),false);
    const out=path.resolve(process.env.SCREENSHOT_DIR || "screenshots");
    mkdirSync(out,{recursive:true});
    await page.screenshot({path:path.join(out,"jarforge-desktop.png"),fullPage:true});
    // Exercise the actual UI against a fake native CLI. Do not open the
    // external provider URL; no real sign-in or account access occurs.
    page.once("dialog",dialog=>dialog.accept());
    await page.getByRole("button",{name:"Start GitHub browser sign-in"}).click();
    await page.getByText("ABCD-1234",{exact:true}).waitFor();
    assert.equal(await page.getByRole("link",{name:"Open official GitHub sign-in"}).getAttribute("href"),"https://github.com/login/device");
    assert.equal(await page.getByText("private-provider-output",{exact:false}).count(),0);
    await page.getByText("Last verified as fixture-user.",{exact:false}).waitFor();
    assert.equal(await page.getByText("ABCD-1234",{exact:true}).count(),0);
    await page.getByRole("button",{name:"Verify account",exact:true}).click();
    await page.getByText("Read-only access verified in this session.",{exact:true}).waitFor();
    await page.screenshot({path:path.join(out,"jarforge-connected-fixture.png"),fullPage:true});
    const mobile=await browser.newContext({viewport:{width:390,height:844},isMobile:true,deviceScaleFactor:1,hasTouch:true});
    const phone=await mobile.newPage();
    await phone.goto(secretURL);
    await phone.getByText("11 / 11 found",{exact:true}).waitFor();
    assert.equal(await phone.evaluate(()=>document.documentElement.scrollWidth>window.innerWidth),false);
    await phone.screenshot({path:path.join(out,"jarforge-mobile.png"),fullPage:true});
    const noToken=await mobile.newPage();
    await noToken.goto(origin);
    await noToken.getByText("Setup link is missing or expired.",{exact:false}).waitFor();
    assert.equal(await noToken.getByRole("button",{name:"Refresh",exact:true}).isEnabled(),false);
    console.log("Browser smoke passed: desktop, mobile, GitHub device-flow fixture, registry, refresh and missing-token behavior.");
  } finally {
    if(browser) await browser.close();
    if(child) { child.kill(); await new Promise(resolve=>{if(child.exitCode!==null||child.signalCode!==null)resolve();else child.once("exit",resolve)}); }
    rmSync(temp,{recursive:true,force:true});
  }
}
main().catch(e=>{
  // Never print the temporary session fragment, even on navigation failure.
  console.error(String(e.message).replace(/#[a-f0-9]{64}/g,"#<redacted>"));
  process.exitCode=1;
});
