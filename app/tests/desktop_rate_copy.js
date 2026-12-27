// Use the actual base parameters, choose both worker definitions and a few
// specific records in the larger resource catalogs. No installation action.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s), all=s=>[...document.querySelectorAll(s)];
  const el=k=>q('#ry-'+k),xb=k=>q('#xb-'+k);
  const result={ok:false,checks:0};
  const message=()=>q('#ry-status,#xb-status')?.textContent||'';
  const check=(v,m)=>{if(!v)throw Error(m+' / '+message());result.checks++;};
  const wait=async(f,m)=>{
    const start=performance.now();
    while(!f()){
      if(performance.now()-start>21000)throw Error(m+' / '+message());
      await new Promise(done=>setTimeout(done,80));
    }
  };
  const set=(node,value,event='change')=>{node.value=String(value);node.dispatchEvent(new Event(event,{bubbles:true}));};
  const rows=()=>all('[data-ry]');
  const fits=()=>all('.dialog,#rate-copy,.ry-row,#ry-scroll,.ry-row .btn').every(n=>!n.clientWidth||
    n.scrollWidth<=n.clientWidth+1&&(n.id==='ry-scroll'||n.scrollHeight<=n.clientHeight+1));
  const group=label=>{
    const option=[...el('group').options].find(o=>o.textContent.startsWith(label));
    check(option,'missing '+label);set(el('group'),option.value);
  };
  const add=(amount,n)=>{
    set(el('amount'),amount,'input');
    check(!el('commit').disabled,'can add');
    el('commit').click();check(el('count').textContent==='草稿 '+n+' 项','draft '+n);
  };
  const ready=()=>wait(()=>el('group')?.options.length&&!q('#rate-copy').inert,'catalog');
  const close=()=>q('.dialog-head [data-action="close-dialog"]').click();
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke&&window.CTWLive,'boot');
    window.navigate('world','rates');await window.CTWLive.refresh();
    await wait(()=>q('[data-file-rate="walk"]'),'rates');
    check(all('[data-file-rate]').length===10&&!q('[data-rate-apply]:enabled'),'file-only entries');
    q('[data-file-rate="walk"]').click();await ready();
    check(rows().length===2&&el('review').disabled&&el('bundle').disabled&&fits(),'empty draft');
    check(el('scroll').textContent.includes('105')&&el('scroll').textContent.includes('120'),'two starting speeds');
    el('all').click();add('1.5',2);
    group('搬运容量');set(el('mode'),'fixed');el('all').click();add(12,4);
    group('攀爬速度');check(rows().length===4,'climb variants');el('all').click();add(2,8);
    group('饥饿速度');el('all').click();add('0.5',10);
    group('补员速度');check(rows().length===1,'respawn interval only');el('all').click();add(2,11);
    group('挖掘耗时');check(!el('next').disabled&&fits(),'paged blocks');
    el('next').click();check(el('range').textContent.includes('36–'),'page 2');
    set(el('source'),'data/blocks.xml');set(el('query'),'dirt','input');
    const dirt=rows().find(r=>r.cells[1].innerText.includes(' · dirt\n'));
    check(dirt&&dirt.cells[3].textContent==='4','dirt from base XML');dirt.cells[1].click();add('0.5',12);
    group('制作速度');set(el('source'),'data/craft_resources.xml');set(el('query'),'iron','input');
    check(rows().length===1&&rows()[0].cells[3].textContent==='x2','iron coefficient');el('all').click();add('2',13);
    group('爆炸范围');el('all').click();add(2,14);
    group('攻击力');set(el('source'),'data/creatures.xml');el('all').click();add('1.5',16);
    el('undo').click();check(el('count').textContent==='草稿 14 项','undo');
    el('redo').click();check(el('count').textContent==='草稿 16 项','redo');
    close();q('[data-file-rate="walk"]').click();await ready();
    check(el('count').textContent==='草稿 16 项'&&el('bundle').disabled,'session draft');
    el('review').click();check(el('review').disabled,'busy');
    await wait(()=>!q('#rate-copy').inert,'review');
    check(!el('bundle').disabled&&rows().length===16&&fits(),'reviewed');
    const values=label=>rows().filter(r=>r.cells[2].textContent===label).map(r=>r.cells[5].textContent).join(',');
    check(values('移动速度')==='158,180'&&values('基础容量')==='12,12','rounding and absolute');
    check(values('工作饥饿间隔')==='700'&&values('空闲饥饿间隔')==='1100','inverse hunger');
    check(values('徒手攻击')==='0.45,0.45'&&values('制作耗时系数')==='x1','fractional');
    check(values('阵亡后补员等待')==='150'&&values('爆炸法术半径')==='4','interval / radius');
    el('bundle').click();el('bundle').click();
    check(xb('total').textContent==='1 类 · 5 份 XML','staged');
    q('#xb-list summary').click();
    check(all('.xb-diff').length===16&&q('#xb-list').innerText.includes('梯子攀爬'),'details');
    for(const k of ['review','export','open','recover']){
      check(!xb(k).disabled,k);
      xb(k).click();await wait(()=>!xb('open').disabled,k);
      if(k==='export'){check(message().includes('xml-project.json'),'exported');xb('clear').click();}
    }
    check(message().includes('已另存 5 份原件'),'restored');
    q('[data-xb-resume]').click();await ready();
    check(el('group').value==='draft'&&el('group').selectedOptions[0].text.includes('全部草稿')&&
      el('resume').hidden&&el('bundle').textContent==='查看整合'&&rows().length===16&&fits(),'reopen identical draft');
    group('移动速度');check(rows().length===2&&el('amount').value==='1','return to parameters');
    el('back').click();check(!xb('recover').disabled,'back to archive');
    check(!window.__CTW_ERRORS?.length,'page errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,340);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
