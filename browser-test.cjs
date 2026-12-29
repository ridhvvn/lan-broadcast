const {spawn}=require('node:child_process');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path');
const app=spawn('dist/lan-broadcast.exe',[process.argv.includes('--local-test') ? '--local-test' : '--self-test'],{stdio:['ignore','pipe','inherit']});
let launched=false, passed=false;
app.stdout.on('data',data=>{
 console.log(String(data).slice(0,120));
 if(String(data).includes('http://')&&!launched){
 launched=true;
 for(let i=0;i<2;i++){
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),'lan-test-'));
 const c=spawn('C:/Program Files/Google/Chrome/Application/chrome.exe',['--user-data-dir='+dir,'--headless','--no-first-run','--disable-background-networking','--mute-audio','http://127.0.0.1:8080/screen/'],{stdio:'ignore'});
 setTimeout(()=>c.kill(),8000);
 }
 }
 if(String(data).includes('2 viewers'))passed=true;
});
app.on('exit',code=>{process.exitCode=code||Number(!passed)});
