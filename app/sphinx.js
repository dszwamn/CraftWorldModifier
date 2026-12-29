// Controls for an existing single-player Sphinx. Map edits and game combat
// decisions are intentionally out of scope. Polling never issues a command.
window.CTWSphinx=(()=>{
  'use strict';
  const states={sleeping:'沉睡中',rising:'正在苏醒',idle:'已醒 · 待机',attacking:'正在攻击',calling:'正在召援',dying:'正在退场'};
  const operations={wake:'唤醒',seek:'立即索敌',rally:'原版召援',support:'定点补援'};
  const allies=['scarab_assault','gorgoyle_mummy','scarab_defender'];
  const point=p=>'('+p.col+', '+p.row+')';
  const same=(a,b)=>a?.col===b.col&&a.row===b.row;
  const fixed=n=>Number(n.toFixed(1)).toString();
  const timer=t=>Math.floor(Math.ceil(t)/60)+':'+String(Math.ceil(t)%60).padStart(2,'0');
  const invalid='个体或世界发生了变化，请重新读取。';
  const missing='这只斯芬克斯暂时无法核对，请重新读取。';
  const html=`
    <div class="sp-box">
      <div class="sp-left">
        <div class="sp-heading"><b>索敌范围</b><span id="sp-radius"></span></div>
        <div class="sp-field">
          <canvas id="sp-map" tabindex="0" aria-label="斯芬克斯附近地图，点击绿色格子选择援军落点，左右方向键切换"></canvas>
          <small id="sp-hover" hidden></small>
        </div>
        <div class="sp-key">
          <span>本体</span><span>居民</span><span>援军</span><span>可落脚</span>
        </div>
        <p id="sp-near">正在读取附近居民…</p>
      </div>
      <div class="sp-control">
        <div class="sp-heading"><b id="sp-life">核对生命中…</b><button class="textbtn" id="sp-refresh" type="button">刷新状态</button></div>
        <div class="sp-row" id="sp-wake-row">
          <div><b>唤醒本体</b><small id="sp-wake-hint">核对中</small></div>
          <button class="btn primary" type="button" id="sp-wake" disabled>唤醒</button>
        </div>
        <div class="sp-row" id="sp-seek-row">
          <div><b>下次索敌 <strong id="sp-attack-in">—</strong></b><small id="sp-attack-hint"></small></div>
          <button class="btn" type="button" id="sp-seek" disabled>立即索敌</button>
        </div>
        <div class="sp-row" id="sp-rally-row">
          <div><b>下次召援 <strong id="sp-rally-in">—</strong></b><small id="sp-rally-hint"></small></div>
          <button class="btn" type="button" id="sp-rally" disabled>原版召援</button>
        </div>
        <div class="sp-reinforce">
          <div class="sp-heading"><b>定点补援</b><span id="sp-allies"></span></div>
          <p id="sp-support-hint">独立放置敌方生物。不会改动原版召援计时。</p>
          <div class="sp-inputs">
            <select aria-label="援军兵种" id="sp-species" disabled></select>
            <label>数量 <input aria-label="援军数量" id="sp-count" type="number" min="1" max="10" step="1" value="1" disabled></label>
          </div>
          <div class="sp-foot">
            <div><b id="sp-destination">未选点</b><small id="sp-floor"></small></div>
            <button class="btn soft" id="sp-support" type="button" disabled>定点补援</button>
          </div>
        </div>
        <section id="sp-log" aria-label="本次观察">
          <div class="sp-heading"><b>本次观察</b><span>仅记录面板打开期间</span></div>
          <ol id="sp-events"></ol>
        </section>
      </div>
    </div>`;

  function mount(ctx){
    const {editor,dialog,map,target,owner,invoke,current,note,reset,notify,receiptButton}=ctx;
    editor.innerHTML=html;
    const panel=editor.firstElementChild;
    const q=id=>panel.querySelector('#sp-'+id);
    const title=dialog.querySelector('#cm-environment'),explain=dialog.querySelector('#cm-rule');
    const species=q('species'),count=q('count'),canvas=q('map'),hover=q('hover');
    const profiles=allies.map(id=>map.catalog.find(x=>x.id===id)).filter(Boolean);
    const common={pid:owner.pid,world_session:owner.world_session,target};
    let active=true,flight=0,reviewing=false,expiry=0,poll=0,reading=false,readVersion=0;
    let state=null,destination=null,floors=[],squares=null,terrainId='',tiles='';
    const attached=()=>active&&panel.isConnected;
    const live=()=>attached()&&current();
    const within=(a,b)=>a&&b&&same(a,b)&&a.serial===b.serial;
    const belongs=r=>r?.pid===owner.pid&&r.world_session===owner.world_session&&within(r.target,target);
    const valid=r=>belongs(r)&&r.ok===true&&Object.hasOwn(states,r.phase)&&Number.isFinite(r.hp)&&r.hp>0&&Number.isFinite(r.max_hp)&&
      Number.isFinite(r.attack_in)&&Number.isFinite(r.rally_in)&&r.block&&Array.isArray(r.species)&&
      r.nearby?.radius_x>0&&r.nearby.radius_y>0&&Array.isArray(r.nearby.residents);
    const soldier=()=>profiles.find(p=>p.id===species.value);
    const howMany=()=>Number(count.value);
    const enough=()=>Number.isInteger(howMany())&&howMany()>=1&&howMany()<=10;
    const allowed=p=>p?.enabled&&!p.single_only&&state?.species.some(x=>x.id===p.id&&x.supported);
    const label=p=>p.name||p.id;
    const error=e=>String(e?.message||e);
    function inRange(col,row){
      const n=state.nearby;
      const x=(col+.5-(n.center_x??target.col+.5))/n.radius_x;
      const y=(row+.5-(n.center_y??target.row+.5))/n.radius_y;
      return x*x+y*y<=1;
    }
    function findFloors(){
      const p=soldier();
      floors=[];
      if(!allowed(p)){destination=null;return;}
      if(terrainId!==p.id){tiles=ctx.terrainFor(p);terrainId=p.id;}
      const dx=Math.ceil(state.nearby.radius_x)+1,dy=Math.ceil(state.nearby.radius_y)+1;
      for(let y=Math.max(target.row-dy,0);y<=Math.min(map.height-1,target.row+dy);y++){
        for(let x=Math.max(0,target.col-dx);x<=Math.min(map.width-1,target.col+dx);x++){
          if(tiles[y*map.width+x]==='+'&&inRange(x,y))floors.push({col:x,row:y});
        }
      }
      if(!destination||!floors.some(p=>same(p,destination))){
        const distance=p=>(p.col-target.col)**2+(p.row-target.row)**2;
        destination=floors.reduce((a,b)=>!a||distance(b)<distance(a)?b:a,null);
      }
    }
    function paint(){
      if(!attached())return;
      const w=canvas.clientWidth,h=canvas.clientHeight,dpr=window.devicePixelRatio||1;
      if(w<4||h<4)return;
      canvas.width=Math.round(w*dpr);canvas.height=Math.round(h*dpr);
      const g=canvas.getContext('2d');
      g.setTransform(dpr,0,0,dpr,0,0);
      g.fillStyle='#101a21';g.fillRect(0,0,w,h);
      if(!state){squares=null;return;}
      const n=state.nearby;
      const unit=Math.min(w/(n.radius_x*2+3),h/(n.radius_y*2+3));
      const ox=w/2-(target.col+.5)*unit,oy=h/2-(target.row+.5)*unit;
      const x=p=>ox+(p.col+.5)*unit,y=p=>oy+(p.row+.5)*unit;
      squares={ox,oy,unit};
      const colors={'#':'#805c45','+':'#213540','~':'#386f95','?':'#10171c','!':'#10171c'};
      for(let j=Math.max(0,Math.floor(-oy/unit));j<Math.min(map.height,Math.ceil((h-oy)/unit));j++){
        for(let i=Math.max(0,Math.floor(-ox/unit));i<Math.min(map.width,Math.ceil((w-ox)/unit));i++){
          const tile=map.terrain[j*map.width+i];
          g.fillStyle=colors[tile]||'#213540';
          g.fillRect(ox+i*unit,oy+j*unit,unit-.65,unit-.65);
        }
      }
      g.beginPath();
      g.ellipse(ox+(n.center_x??target.col+.5)*unit,oy+(n.center_y??target.row+.5)*unit,
        n.radius_x*unit,n.radius_y*unit,0,0,2*Math.PI);
      g.fillStyle='rgba(255,181,101,.065)';g.fill();
      g.setLineDash([5,4]);g.strokeStyle='#ffbc6e';g.lineWidth=1.4;g.stroke();g.setLineDash([]);
      floors.forEach(p=>{
        g.fillStyle='#5cc898';
        g.fillRect(x(p)-unit*.47,y(p)-unit*.45,unit*.9,unit*.9);
      });
      if(destination){
        g.fillStyle='#ffcb73';g.strokeStyle='#fff5d5';g.lineWidth=1.5;
        g.fillRect(x(destination)-unit*.49,y(destination)-unit*.49,unit*.98,unit*.98);
        g.strokeRect(x(destination)-unit*.49,y(destination)-unit*.49,unit*.98,unit*.98);
      }
      const dot=(p,color,r)=>{
        g.beginPath();g.arc(x(p),y(p),r,0,Math.PI*2);
        g.fillStyle=color;g.fill();g.lineWidth=1.5;g.strokeStyle='#10161c';g.stroke();
      };
      for(const a of n.allies||[])dot(a,'#ff917f',Math.max(3,unit*.25));
      for(const r of n.residents)dot(r,'#96d7ff',Math.max(3,unit*.25));
      dot(target,'#ffca76',Math.max(5,unit*.39));
      g.lineWidth=1.6;g.strokeStyle='#ffe3ae';g.stroke();
      g.font='bold 12px system-ui';g.textAlign='center';
      g.lineWidth=4;g.strokeStyle='#17232b';
      g.strokeText('斯芬克斯',x(target),y(target)-unit*.5-5);
      g.fillStyle='#ffe7b3';g.fillText('斯芬克斯',x(target),y(target)-unit*.5-5);
    }

    function controls(){
      const b=state?.block;
      for(const k of ['wake','seek','rally']){
        q(k).disabled=!state||reviewing||ctx.busy()||!!b[k];
        q(k).title=b?.[k]||operations[k];
      }
      const available=state&&!!allowed(soldier());
      species.disabled=!state||!profiles.some(allowed)||ctx.busy();
      count.disabled=!available||ctx.busy();
      const why=state&&(b.support||(!available?'本局缺少可用的援军。':
        !enough()?'数量应为 1–10 的整数。':!destination?'附近没有可用的地面。':''));
      q('support').title=why||'核对兵种、数量与落点';
      q('support').disabled=!state||!!why||reviewing||ctx.busy();
      q('destination').textContent=destination?'落点 '+point(destination):'未选点';
      q('floor').textContent=!state?'':why||'点击绿色格子更换落点';
      q('floor').classList.toggle('sp-hint',!!why);
      q('refresh').disabled=reading||ctx.busy();
    }
    function record(text){
      const line=document.createElement('li'),when=document.createElement('time');
      when.textContent=new Date().toLocaleTimeString('zh-CN',{hour12:false});
      line.append(when,text);
      const list=q('events');
      list.prepend(line);
      while(list.childElementCount>3)list.lastElementChild.remove();
    }
    function observe(r){
      if(!state){
        record('已核对个体 · '+states[r.phase]);
      }else if(r.phase!==state.phase){
        if(r.phase==='attacking')record('攻击动作 · '+r.targets+' 个目标');
        else if(r.phase==='calling')record('召援动作 · 等待生物出现');
        else if(state.phase==='calling'&&r.phase==='idle')record('召援动画结束 · 附近援军 '+(r.nearby.allies?.length??'未核实'));
        else record(states[r.phase]);
      }else if(state.phase==='idle'){
        if(r.rally_in>state.rally_in+1)record('召援计时已重置');
        else if(r.attack_in>state.attack_in+1)record('索敌计时已重置');
      }
      if(state&&r.hp<state.hp)record('生命下降 '+fixed(state.hp-r.hp));
    }
    function display(r){
      if(!valid(r))throw Error(r?.error||invalid);
      observe(r);
      state=r;
      const n=r.nearby, b=r.block, asleep=['sleeping','rising'].includes(r.phase);
      if(title.textContent!==states[r.phase])title.textContent=states[r.phase];
      title.dataset.phase=r.phase;
      explain.textContent=r.shrine?'此个体与神庙关联，由关卡事件管理。':
        r.waiting?'动作切换中，正在等待游戏更新。':r.phase==='sleeping'?'可在当前存档直接唤醒。醒来后会攻击居民。':
        r.phase==='rising'?'正在起身，动画结束后会自动索敌。':r.phase==='dying'?'本体即将离开场景。':
        '本体会自行索敌与召援。刷新只读取状态。';
      q('life').textContent='生命 '+fixed(r.hp)+' / '+fixed(r.max_hp);
      q('radius').textContent='半径约 '+fixed(n.radius_x)+' 格';
      panel.dataset.sleep=String(asleep);
      q('wake-row').hidden=false;
      q('wake').textContent=asleep?'唤醒':r.phase==='dying'?'退场中':'已唤醒';
      q('wake').classList.toggle('primary',asleep);
      q('wake-hint').textContent=asleep?(b.wake||'无需退出或重新读档'):'起身后由游戏自行行动';
      q('attack-in').textContent=asleep?'—':timer(r.attack_in);
      q('rally-in').textContent=asleep?'—':timer(r.rally_in);
      q('attack-hint').textContent=r.phase==='attacking'?'正在攻击 · '+r.targets+' 个目标':
        b.seek||(!n.residents_known?'目标由游戏选择。':n.residents.length?'范围内有居民，由游戏选择目标。':'范围内暂无居民，可能不会出手。');
      q('rally-hint').textContent=r.phase==='calling'?'正在召援 · 待出场 '+r.queued_allies+' 只':
        !r.native_rally?'本局缺少兵种，可能只播动画。':b.rally||'本轮预计 '+r.wave+' 只，以实际出现为准。';
      q('near').textContent=!n.residents_known?'暂未读到居民位置。':n.nearest?
        '最近居民 · '+(n.nearest.name||'未命名')+' '+point(n.nearest)+' · 约 '+fixed(n.nearest.distance)+' 格'+
            (n.nearest.within?' · 范围内 '+n.residents.length+' 人':' · 范围外'):'本局暂未发现居民。';
      q('allies').textContent=Array.isArray(n.allies)?'附近 '+n.allies.length+' 只':'名单未核实';
      q('support-hint').textContent=asleep?'醒来后可选择兵种和落点。':
        r.native_rally?'独立生成敌方生物，不影响原版计时。':'跨世界生成敌方生物，不改原版计时。';
      const options=profiles.map(p=>[p.id,label(p)+(allowed(p)?'':' · 不可用'),!allowed(p)]);
      const key=JSON.stringify(options);
      if(species.dataset.options!==key){
        const old=species.value;
        species.replaceChildren(...options.map(([id,name,disabled])=>{
          const opt=new Option(name,id);opt.disabled=disabled;return opt;
        }));
        species.dataset.options=key;
        species.value=profiles.find(p=>p.id===old&&allowed(p))?.id||profiles.find(allowed)?.id||'';
      }
      findFloors();controls();paint();
    }
    function failRead(message){
      state=null;destination=null;floors=[];delete panel.dataset.sleep;
      title.textContent='状态未核实';delete title.dataset.phase;
      explain.textContent=message;
      q('wake-row').hidden=true;
      q('support-hint').textContent='核实个体后才能补援。';
      q('life').textContent='生命 —';
      for(const k of ['attack-in','rally-in','allies','radius'])q(k).textContent='—';
      for(const k of ['attack-hint','rally-hint'])q(k).textContent='暂不可用';
      q('near').textContent='请刷新状态或重新读取生物目录。';
      controls();paint();
    }
    function schedule(){
      clearTimeout(poll);
      if(attached()&&!reviewing&&current()){
        poll=setTimeout(()=>{if(document.hidden)schedule();else refresh();},
          !state?5000:['rising','calling','attacking'].includes(state.phase)?960:2400);
      }
    }
    async function refresh(){
      if(!attached()||reading||reviewing||ctx.busy())return;
      if(!current())return failRead(invalid);
      clearTimeout(poll);
      const v=++readVersion;
      reading=true;controls();
      try{
        const r=await invoke('read_sphinx',common);
        if(attached()&&v===readVersion){
          if(!current())throw Error(invalid);
          display(r);
        }
      }catch(e){if(attached()&&v===readVersion)failRead(error(e)||missing);}
      finally{
        if(attached()&&v===readVersion){reading=false;controls();schedule();}
      }
    }
    function cancel(){
      clearTimeout(expiry);
      if(!reviewing)return;
      flight++;reviewing=false;
      if(attached()){controls();schedule();}
    }
    function reviewText(op,r,p,n,pt){
      const who='斯芬克斯 #'+target.serial+' '+point(target);
      if(op==='support')return label(p)+' × '+n+' · '+point(pt)+(r.cross_world?' · 跨世界':'')+
        '。援军会攻击居民，逐只核对，不能撤销。';
      if(op==='wake')return '唤醒 '+who+'。它会自行攻击并召援，不能撤销。';
      if(op==='seek')return '让 '+who+' 提前索敌。'+(!r.nearby.residents_known?'尚未核实附近居民。':
        r.nearby.residents.length?'附近有 '+r.nearby.residents.length+' 名居民，可能受到攻击。':'当前范围内没有居民。')+
        '有无目标由游戏判定。';
      return '让 '+who+' 提前召援。预计 '+r.wave+' 只敌方生物，数量由游戏决定。';
    }
    async function review(op){
      if(!live()||ctx.busy()||reviewing||!state||q(op).disabled)return;
      reset();clearTimeout(poll);
      readVersion++;reading=false;
      const version=++flight;
      reviewing=true;controls();
      const p=soldier(),n=howMany(),pt=destination&&{...destination};
      const support=op==='support';
      note('正在核对'+operations[op]+'…','pending');
      try{
        const r=await (support?invoke('preview_sphinx_support',{...common,species:p.id,point:pt,quantity:n}):
          invoke('preview_sphinx_action',{...common,action:op}));
        if(!attached()||version!==flight)return;
        if(!current())throw Error(invalid);
        if(!r?.ok)throw Error(r?.error||missing);
        if(!belongs(r)||!Number.isSafeInteger(r.ticket)||r.ticket<1)throw Error(invalid);
        if(support){
          if(r.species!==p.id||!same(r,pt)||!Array.isArray(r.points)||r.points.length!==n||
              !r.points.every(a=>Array.isArray(a)&&a[0]===pt.col&&a[1]===pt.row))throw Error('兵种、落点或数量不一致，请重新核对。');
        }else{
          if(r.action!==op||!valid(r)||r.block[op])throw Error(r.block?.[op]||invalid);
          display(r);
        }
        note(reviewText(op,r,p,n,pt),'ready');
        receiptButton('取消',()=>{reset();refresh();},'sp-cancel');
        receiptButton('确认'+operations[op],async()=>{
          if(!attached()||version!==flight||ctx.busy()||!reviewing)return;
          if(!current()||support&&(species.value!==p.id||howMany()!==n||!same(destination,pt))){
            reset();note(invalid,'error');return;
          }
          clearTimeout(expiry);flight++;
          try{
            if(support){
              await ctx.sendSupport({ticket:r.ticket,species:p.id,name:label(p),points:Array.from({length:n},()=>({...pt}))});
            }else await commit(op,r.ticket);
          }finally{
            if(attached()){reviewing=false;controls();refresh();}
          }
        },'sp-confirm',true);
        expiry=setTimeout(()=>{
          if(attached()&&flight===version&&!ctx.busy()){
            reset();note('确认已过期，请重新核对。','notice');refresh();
          }
        },29500);
      }catch(e){
        if(!attached()||flight!==version)return;
        cancel();note(error(e),'error');refresh();
      }
    }
    async function commit(op,ticket){
      if(!ctx.lock())return;
      note('正在等待游戏确认'+operations[op]+'…','pending');
      try{
        const r=await invoke('apply_sphinx_action',{...common,action:op,ticket});
        if(!attached())return;
        if(r?.submitted===false){note(r.error||missing,'error');return;}
        if(!current()||!belongs(r)||r.action!==op||r.submitted!==true||!r.message)
          throw Error('本次动作未核实。');
        if(valid(r.current))display(r.current);
        const style=!r.ok?'error':r.state==='searched'||r.state==='rally'&&!r.added?.length?'notice':'verified';
        note(r.message,style);
        if(r.added?.length)notify('新援军 · '+r.added.map(a=>'#'+a.serial).join('、'));
      }catch(e){
        if(attached())note(error(e)+' 请先查看游戏状态，勿重复提交。','error');
      }finally{
        ctx.unlock();
        if(live())try{await ctx.onDone();}catch{notify('请手动刷新生物名单。');}
      }
    }

    function cell(e){
      if(!squares)return null;
      const rect=canvas.getBoundingClientRect();
      const {unit,ox,oy}=squares;
      const c={col:Math.floor((e.clientX-rect.left-ox)/unit),row:Math.floor((e.clientY-rect.top-oy)/unit)};
      return c.col>=0&&c.col<map.width&&c.row>=0&&c.row<map.height?c:null;
    }
    function choose(p){
      if(!p||!live()||ctx.busy()||!state)return;
      const found=floors.find(v=>same(v,p));
      reset();
      if(!found){
        note('请点选范围内的绿色地面。','notice');return;
      }
      destination=found;
      paint();controls();
    }
    canvas.onclick=e=>choose(cell(e));
    canvas.onpointermove=e=>{
      const p=cell(e);hover.hidden=!p;
      if(p)hover.textContent=point(p)+(floors.some(v=>same(v,p))?' · 可落脚':'');
    };
    canvas.onpointerleave=()=>hover.hidden=true;
    canvas.onkeydown=e=>{
      if(!floors.length||!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key))return;
      e.preventDefault();e.stopPropagation();
      const i=floors.findIndex(v=>same(v,destination));
      choose(floors[(i+floors.length+(['ArrowRight','ArrowDown'].includes(e.key)?1:-1))%floors.length]);
    };
    species.onchange=()=>{reset();findFloors();controls();paint();};
    count.oninput=()=>{reset();controls();};
    q('refresh').onclick=()=>{reset();refresh();};
    for(const op of Object.keys(operations))q(op).onclick=()=>review(op);
    const observer=new ResizeObserver(paint);
    observer.observe(canvas);
    if(Number.isSafeInteger(target.serial)&&Number.isInteger(target.col)&&Number.isInteger(target.row)){
      refresh();
    }else failRead(missing);
    return {cancel,destroy(){
      active=false;readVersion++;flight++;
      observer.disconnect();clearTimeout(poll);clearTimeout(expiry);
      delete title.dataset.phase;
    }};
  }
  return Object.freeze({mount});
})();
