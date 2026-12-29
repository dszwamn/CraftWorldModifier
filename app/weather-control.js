// World → Weather. One map camera for this panel only. Jobs are owned by Rust.
window.CTWWeather=function({invoke,dialog,escape,icon,mapPalette,mapViewport,connection,writable,refresh,history}){
  const symbols={
    sunny:'<circle cx="12" cy="12" r="4.5"/><path d="M12 1v3m0 16v3M1 12h3m16 0h3M4 4l2.25 2.25m11.5 11.5L20 20M4 20l2.25-2.25m11.5-11.5L20 4"/>',
    rain:'<path d="M6 14a4 4 0 0 1-.4-8A6 6 0 0 1 17 7a3.7 3.7 0 1 1 1 7H6Zm2 3-1 3m6-3-1 5m6-5-1 3"/>',
    snow:'<path d="M12 2v20M3.3 7l17.4 10M3.3 17 20.7 7M9 4l3 3 3-3M9 20l3-3 3 3M4 10l4-.5-.7-4M16.7 18.5 16 14.5l4-.5M4 14l4 .5-.7 4M16.7 5.5 16 9.5l4 .5"/>',
    normal:'<path d="M20 4C12 5 3 4 4 14c1 9 16 5 16-10ZM3 21l11-11"/>',
    hot:'<path d="M9 5a3 3 0 0 1 6 0v8a5 5 0 1 1-6 0ZM12 8v10m6-13h3m-3 4h2"/>',
    tornado:'<path d="M2 5h14c5 0 5-4 1-4M5 9h15m-13 4h10m-8 4h6m-6 4h2"/>',
    lightning:'<path d="M14 2 4 14h7l-1 8 10-13h-7Z"/>',
    fire_rain:'<path d="M12 2c1 6-6 6-4 12-3-1-3-4-3-4-5 14 17 17 15 3-.3-2-2-5-4-7 .5 3-.5 4-1 4 0-4-2-7-3-8Z"/>'
  };
  const glyph=k=>'<svg class="i wx-symbol" data-symbol="'+k+'" viewBox="0 0 24 24" aria-hidden="true">'+(symbols[k]||symbols.sunny)+'</svg>';
  const climates=['寒冷','温带','炎热'];
  const labels={sunny:'晴天',rain:'降雨',snow:'降雪',tornado:'龙卷风',lightning:'闪电',fire_rain:'火雨'};
  const intensity=(snow,n)=>(snow?['','小雪','中雪','大雪']:['','小雨','中雨','暴雨'])[n];
  const tabs={sky:'全图天气',band:'局部雨雪',climate:'地区气候',special:'特殊天气'};
  const time=n=>{
    n=Math.max(0,Math.ceil(n));
    return [Math.floor(n/3600),Math.floor(n/60)%60,n%60].slice(n<3600?1:0).map(x=>String(x).padStart(2,'0')).join(':');
  };
  const validInt=(n,a,b)=>Number.isInteger(n)&&n>=a&&n<=b;
  const match=(a,b)=>a&&b&&a.pid===b.pid&&a.world_session===b.world_session;
  const owner=s=>({pid:s.pid,world_session:s.world_session});
  const mark=(name,value)=>'<span class="wx-caption">'+name+'</span><strong id="wx-'+value+'">—</strong>';
  function layout(){
    return '<div class="wx-display">'+
      '<section class="panel wx-reading" aria-label="当前天气">'+
      '<div class="wx-actual"><div id="wx-main-icon">'+glyph('sunny')+'</div><div>'+mark('当前天气','state')+'</div></div>'+
      '<div>'+mark('地区气候','current-climate')+'<small id="wx-region"></small></div>'+
      '<div><span class="wx-caption" id="wx-clock-label">下次自然降水</span><strong id="wx-clock" class="mono">—</strong></div>'+
      '<div>'+mark('降水强度','forced')+'<small id="wx-flash"></small></div></section>'+
      '<section class="panel wx-map"><div class="wx-map-heading"><h2>'+icon('map')+' 天气范围</h2>'+
      '<span id="wx-dims" class="mono"></span><div id="wx-map-tools" hidden>'+
      '<button class="btn small" id="wx-home">矮人中心</button>'+
      '<button class="btn small" id="wx-zoom-out" aria-label="缩小地图">−</button><span id="wx-zoom" class="mono">100%</span>'+
      '<button class="btn small" id="wx-zoom-in" aria-label="放大地图">＋</button><button class="btn small" id="wx-fit">全图</button></div></div>'+
      '<div class="wx-stage"><canvas hidden id="wx-canvas" aria-label="天气地图，滚轮缩放，拖动平移，点击选点"></canvas>'+
      '<div id="wx-empty" class="help">正在读取本局地图…</div></div>'+
      '<div id="wx-map-status" hidden><span id="wx-terrain"></span><span id="wx-hover"></span></div></section>'+
      '<section class="panel wx-job" aria-live="polite"><div><b id="wx-job-title">天气控制</b><span id="wx-remaining" class="mono"></span>'+
      '<p id="wx-message">正在读取游戏状态…</p></div><button type="button" class="btn" id="wx-stop" hidden>停止并恢复</button></section>'+
      '</div><section class="panel wx-settings"><nav class="wx-nav" aria-label="天气类型">'+
      Object.entries(tabs).map(([k,v])=>'<button type="button" data-wx-tab="'+k+'">'+v+'</button>').join('')+'</nav>'+
      '<div class="wx-body" id="wx-fields"></div><div class="wx-submit"><p id="wx-rule"></p>'+
      '<button class="btn primary full" id="wx-apply" disabled>应用天气</button></div></section>';
  }
  function options(key,values,value,art=false){
    return '<div class="wx-options'+(art?' wx-cards':'')+'">'+values.map(([id,name,pic])=>
      '<button type="button" data-wx-key="'+key+'" data-val="'+id+'" aria-pressed="'+(value===id)+'">'+
      (pic?glyph(pic):'')+name+'</button>').join('')+'</div>';
  }
  const title=s=>'<div class="wx-caption">'+s+'</div>';
  const input=(f,k,n,min,max,step=1)=>'<label><span class="wx-caption">'+n+'</span><input class="mono" type="number" id="wx-'+k+'" data-wx-number="'+k+'" min="'+min+'" max="'+max+'" step="'+step+'" value="'+(Number.isFinite(f[k])?f[k]:'')+'"></label>';
  const group=(...fields)=>'<div class="wx-group">'+fields.join('')+'</div>';
  const normal=()=>({tab:'sky',sky:'rain',band:'rain',special:'tornado',climate:0,level:2,style:'once',bandStyle:'time',
    climateStyle:'time',climateMode:'linked',seconds:60,col:0,row:0,width:24,end:0,move:'fixed',pick:'start',speed:2,interval:500,
    tornadoCount:1,fireCount:1,flashCount:1,tornadoMode:'once',flashMode:'once',specialSeconds:30});
  let host=null,view=null,mapRev=0,clock=null,pending=null,reading=null,task=null,sequence=0,grid=null,center=null,
      changed=false,busy=false,f=normal(),notice='',invalid='',stageError='',lastFetch=0,connectionKey='',pendingDialog=null,ownerKey='';
  const q=k=>host?.querySelector('#wx-'+k);
  const top=k=>document.getElementById('wx-'+k);
  const show=(k,v)=>{const n=q(k);if(n&&n.textContent!==String(v))n.textContent=String(v);};
  const active=()=>!!host?.isConnected;
  const usable=s=>!!s&&s.ok===true&&s.build===27594712&&Number.isSafeInteger(s.pid)&&s.pid===connection().pid&&
    /^[0-9a-f]{64}$/.test(s.world_session)&&(!connection().world_session||s.world_session===connection().world_session)&&
    validInt(s.width,1,1000)&&validInt(s.height,1,1000)&&Number.isSafeInteger(s.sequence)&&
    validInt(s.weather?.climate,0,2)&&validInt(s.weather?.level,0,3)&&validInt(s.weather?.forced,0,3)&&
    Number.isFinite(s.weather?.timer)&&Number.isFinite(s.weather?.phase)&&['clear','rain','snow','changing'].includes(s.weather?.kind);
  const running=()=>!!task?.running;
  const current=()=>active()&&writable()&&usable(reading);
  const mapOk=()=>current()&&match(grid,reading)&&grid.width===reading.width&&grid.height===reading.height;
  const needsMap=()=>f.tab==='band'||f.tab==='special'&&f.special!=='lightning';
  const size=()=>({w:reading?.width||1,h:reading?.height||1});
  const choice=()=>f.tab==='special'?f.special:f.tab==='sky'?f.sky:f.tab==='band'?f.band:'climate';

  function fields(){
    host.dataset.tab=f.tab;
    const {w,h}=size(),k=choice(),band=f.tab==='band',snow=k==='snow';
    let html='';
    host.querySelectorAll('[data-wx-tab]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.wxTab===f.tab)));
    if(f.tab==='climate'){
      html+=options('climate',[[0,'寒冷','snow'],[1,'温带','normal'],[2,'炎热','hot']],f.climate,true);
      html+=options('climateMode',[['linked','联动天气'],['only','只改气候']],f.climateMode);
      if(f.climateMode==='linked'&&f.climate!==2){
        html+=title('立即'+(f.climate===0?'降雪':'降雨'))+options('level',[1,2,3].map(x=>[x,intensity(f.climate===0,x)]),f.level);
      }else{
        html+='<p class="wx-note">'+(f.climateMode==='linked'?'切换为炎热气候，同时结束降水并保持晴天。':'保留当前天气。气候影响后续自然降水，短时间内可能看不到变化。')+'</p>';
      }
    }else{
      const names=band?['rain','snow']:f.tab==='special'?['tornado','lightning','fire_rain']:['sunny','rain','snow'];
      html+=options(f.tab,names.map(x=>[x,labels[x],x]),k,true);
    }
    if(k==='rain'||k==='snow'){
      html+=title('降水强度')+options('level',[1,2,3].map(x=>[x,intensity(snow,x)]),f.level);
    }
    if(band){
      html+=group(input(f,'col','中心列 X',0,w-1),input(f,'width','宽度（格）',4,w));
      html+=options('move',[['fixed','固定范围'],['moving','移动雨雪带']],f.move);
      if(f.move==='moving'){
        html+=group(input(f,'end','终点列 X',0,w-1),input(f,'speed','速度（格 / 秒）',0.1,30,0.1));
        html+=options('pick',[['start','在图上选起点'],['end','在图上选终点']],f.pick);
      }
    }
    if(f.tab!=='special'){
      const setting=band?'bandStyle':f.tab==='climate'?'climateStyle':'style';
      const styles=[['time','定时'],['lock','持续锁定']];
      if(setting==='style')styles.unshift(['once',k==='sunny'?'立即放晴':'一次']);
      html+=title('持续方式')+options(setting,styles,f[setting]);
      if(f[setting]==='time')html+=group(input(f,'seconds','持续时间（秒）',1,86400));
    }else{
      if(k!=='lightning')html+=group(input(f,'col',k==='fire_rain'?'落点中心 X':'列 X',0,w-1),
        input(f,'row',k==='fire_rain'?'落点行 Y':'行 Y',k==='fire_rain'?1:0,h-1));
      if(k==='fire_rain')html+=group(input(f,'width','分布宽度（格）',1,w),input(f,'fireCount','火球数',1,30),input(f,'interval','间隔（毫秒）',150,10000));
      else if(k==='tornado'){
        html+=title('放置方式')+options('tornadoMode',[['once','一次生成'],['time','定时补充']],f.tornadoMode);
        html+=group(input(f,'tornadoCount','龙卷风数量',1,Math.min(w,5)),f.tornadoMode==='time'?input(f,'specialSeconds','维持时间（秒）',1,600):'');
      }else{
        html+=title('闪电方式')+options('flashMode',[['once','天空闪电'],['time','持续雷暴']],f.flashMode);
        html+=group(input(f,'flashCount',f.flashMode==='time'?'开场闪电数':'闪电次数',1,30),input(f,'interval','间隔（毫秒）',150,10000));
        if(f.flashMode==='time')html+=group(input(f,'specialSeconds','雷暴时间（秒）',1,600));
      }
    }
    q('fields').innerHTML=html;
    updateForm();
  }

  function plan(){
    const {w,h}=size(),k=choice();
    const n=(key,min,max,integer=true)=>{
      const v=f[key];if(!Number.isFinite(v)||v<min||v>max||integer&&!Number.isInteger(v)){
        const label=q(key)?.closest('label')?.querySelector('span')?.textContent||'数值';
        throw Error(label+'应为 '+min+' 到 '+max+(integer?' 之间的整数':' 之间的数值'));
      }
      return v;
    };
    const duration=m=>m==='once'?null:m==='lock'?0:n('seconds',1,86400);
    if(f.tab==='climate')return {kind:'climate',climate:f.climate,seconds:duration(f.climateStyle),
      ...(f.climateMode==='linked'?{weather:f.climate===2?0:f.level}:{})};
    if(f.tab==='sky'){
      if(k==='sunny'&&f.style==='once')return {kind:'clear'};
      return {kind:k,...(k==='sunny'?{}:{level:f.level}),seconds:duration(f.style)};
    }
    if(k==='lightning')return {kind:k,count:n('flashCount',1,30),interval_ms:n('interval',150,10000),seconds:f.flashMode==='once'?0:n('specialSeconds',1,600)};
    const col=n('col',0,w-1);
    if(f.tab==='band'){
      const end=f.move==='moving'?n('end',0,w-1):null;
      if(end===col)throw Error('起点与终点不能相同，请换一列。');
      if(end!==null&&leftEdge(end,f.width)===leftEdge(col,f.width))throw Error('两处覆盖相同范围，请缩窄雨雪带或换一个终点。');
      return {kind:'band',snow:k==='snow',level:f.level,col,width:n('width',4,w),
        speed:end===null?0:n('speed',0.1,30,false)*Math.sign(end-col),end_col:end,seconds:duration(f.bandStyle)};
    }
    const row=n('row',k==='fire_rain'?1:0,h-1);
    return k==='tornado'?{kind:k,col,row,count:n('tornadoCount',1,Math.min(w,5)),seconds:f.tornadoMode==='once'?0:n('specialSeconds',1,600)}:
      {kind:k,col,row,width:n('width',1,w),count:n('fireCount',1,30),interval_ms:n('interval',150,10000)};
  }

  function weatherText(p){
    return p.weather===0?'晴天':intensity(p.climate===0,p.weather);
  }
  function action(p){
    if(!p)return '应用天气';
    if(p.kind==='clear')return '立即放晴';
    if(p.kind==='natural')return '恢复自然天气';
    if(p.kind==='sunny')return '锁定晴天';
    if(p.kind==='climate')return p.weather==null?'仅设为'+climates[p.climate]+'气候':'应用'+climates[p.climate]+'气候和'+weatherText(p);
    if(p.kind==='tornado')return (p.seconds?'维持 ':'生成 ')+p.count+' 股龙卷风';
    if(p.kind==='lightning')return p.seconds?'开启雷暴':'触发 '+p.count+' 次闪电';
    if(p.kind==='fire_rain')return '降下 '+p.count+' 枚火球';
    return (p.kind==='band'?(p.speed?'移动':'局部'):p.seconds===null?'触发':'保持')+intensity(p.kind==='snow'||p.snow,p.level);
  }
  function hint(p){
    switch(p.kind){
      case 'clear':return '结束当前降水，恢复自然倒计时。已落下的积水或积雪会保留。';
      case 'sunny':return '阻止自然降水。停止后恢复自然倒计时。';
      case 'band':return '点击地图选择'+(p.speed?f.pick==='end'?'终点':'起点':'中心')+'。蓝色范围为降水带，游戏镜头附近可见雨雪。'+
        (p.speed?' 到达终点后停留。':'');
      case 'climate':return p.weather==null?'不会立即改变晴雨或地形。停止时恢复原气候。':
        '立即切换到'+weatherText(p)+(p.seconds?'，核实后开始计时。':'，保持到手动停止。')+'停止后恢复原气候，积雪和积水会保留。';
      case 'tornado':return '点击地图选择起点。龙卷风会移动并卷起物体，停止补充不会清除已生成的龙卷风。';
      case 'fire_rain':return '点地图选落点，从第 '+fireTop(p)+' 行降至第 '+p.row+' 行。'+
        (buried(p)?'轨迹经过前景方块，可能看不清。':p.count===1?'单枚落在中心列，增加数量后按宽度分布。':'请将镜头移到橙色轨迹附近。');
      case 'lightning':return p.seconds?'暴雨中约每 2.5 秒触发天空闪光和雷声。等上一次闪光结束后继续。':'原版闪电是短暂的天空闪光和雷声，夜间更明显。不会生成定点雷击。';
      default:return (p.seconds===null?'只触发一场，持续时间由游戏决定。':'停止后恢复原气候并逐渐放晴。')+
        (p.kind==='rain'&&p.level===3?' 暴雨可能伴随闪电和雷声。':'');
    }
  }
  function preview(){try{return plan();}catch{return null;}}
  function leftEdge(x,width){return Math.max(0,Math.min(size().w-width,x-Math.floor(width/2)));}
  function points(p){
    if(!p||!['tornado','fire_rain'].includes(p.kind))return [];
    if(p.count===1)return [[p.col,p.row]];
    const width=p.kind==='tornado'?Math.min(size().w,4*(p.count-1)+1):p.width,left=leftEdge(p.col,width);
    const list=[];
    for(let i=0;i<p.count;i++){
      const col=left+Math.round(i*(width-1)/(p.count-1));
      if(list.at(-1)?.[0]!==col)list.push([col,p.row]);
    }
    return list;
  }
  const fireTop=p=>Math.max(0,p.row-8);
  function buried(p){
    if(!mapOk())return false;
    return points(p).some(([col])=>{
      for(let row=fireTop(p);row<p.row;row++){
        const cell=grid.front[row*grid.width+col];
        if(Number.isInteger(cell)&&cell>=0&&cell!==65535)return true;
      }
      return false;
    });
  }
  function overlay(ctx,v){
    if(!mapOk())return;
    const p=running()&&match(task,reading)?task.plan:preview();
    const {width,height,size:scale,left,top}=v;
    const x=n=>(n-left)*scale, y=n=>(n-top)*scale;
    const dot=(col,row)=>{
      ctx.beginPath();ctx.arc(x(col+.5),y(row+.5),Math.max(2.6,Math.min(scale*.19,5)),0,Math.PI*2);
      ctx.fillStyle='#ffe199';ctx.fill();ctx.strokeStyle='#40321c';ctx.lineWidth=1;ctx.stroke();
    };
    const shade=(a,b,color)=>{
      ctx.fillStyle=color+'36';ctx.fillRect(x(a),0,(b-a)*scale,height);
      ctx.lineWidth=1.6;ctx.strokeStyle=color;ctx.beginPath();
      for(const edge of [a,b]){ctx.moveTo(x(edge),0);ctx.lineTo(x(edge),height)}
      ctx.stroke();
    };
    if(p?.kind==='band'){
      const liveBand=running()&&match(task,reading)&&task.band;
      const a=liveBand?liveBand[0]:leftEdge(p.col,p.width);
      const b=liveBand?liveBand[1]:a+p.width;
      const color=p.snow?'#c5ebff':'#7bd5ff';
      shade(a,b,color);
      if(p.end_col!=null){
        const end=leftEdge(p.end_col,p.width);
        ctx.setLineDash([5,5]);ctx.strokeStyle='#ffe4a3';ctx.lineWidth=1.5;
        ctx.strokeRect(x(end),1,p.width*scale,height-2);ctx.setLineDash([]);
        const from=x((a+b)/2),to=x(end+p.width/2),dir=Math.sign(to-from);
        if(Math.abs(to-from)>12){
          ctx.beginPath();ctx.moveTo(from,46);ctx.lineTo(to,46);
          ctx.lineTo(to-7*dir,41);ctx.moveTo(to,46);ctx.lineTo(to-7*dir,51);ctx.stroke();
        }
      }
      const label=(p.snow?'雪':'雨')+'带  '+Math.floor(a)+' – '+(Math.ceil(b)-1)+' 列';
      ctx.textAlign='center';ctx.textBaseline='middle';ctx.font='bold 12px system-ui';
      const middle=x((a+b)/2),len=ctx.measureText(label).width+18;
      if(x(b)>0&&x(a)<width){
        const cx=Math.min(width-len/2-2,Math.max(len/2+2,middle));
        ctx.fillStyle='#112737ef';ctx.fillRect(cx-len/2,10,len,24);ctx.fillStyle=color;ctx.fillText(label,cx,22);
      }
    }else if(p?.kind==='fire_rain'){
      const targets=points(p),first=targets[0][0],last=targets[targets.length-1][0];
      const y0=y(fireTop(p)+.5),y1=y(p.row+.5),gap=targets.length>1?(last-first)*scale/(targets.length-1):Infinity;
      const side=Math.max(3,scale*.42),r=Math.min(side,Math.max(1.8,Math.min(gap*.29,4.4)));
      ctx.fillStyle='#fa855425';
      ctx.fillRect(x(first+.5)-side,y0,(last-first)*scale+side*2,y1-y0);
      for(const [col] of targets){
        const px=x(col+.5);
        ctx.lineWidth=4;ctx.strokeStyle='#251811ab';ctx.beginPath();ctx.moveTo(px,y0);ctx.lineTo(px,y1);ctx.stroke();
        ctx.lineWidth=1.8;ctx.strokeStyle='#ff9957';ctx.stroke();
        ctx.fillStyle='#ffdd9a';ctx.beginPath();ctx.arc(px,y0,r*.8,0,Math.PI*2);ctx.fill();
        if(gap>8&&y1-y0>10){
          const sy=y1-Math.min(6,(y1-y0)*.29);
          ctx.beginPath();ctx.moveTo(px-3,sy-4);ctx.lineTo(px,sy);ctx.lineTo(px+3,sy-4);ctx.stroke()
        }
        ctx.beginPath();ctx.arc(px,y1,r,0,Math.PI*2);ctx.lineWidth=1.4;
        ctx.fillStyle='#ff805b';ctx.fill();ctx.strokeStyle='#602216';ctx.stroke();
      }
    }
    for(const d of grid.dwarves||[])if(validInt(d.col,0,grid.width-1)&&validInt(d.row,0,grid.height-1))dot(d.col,d.row);
  }
  function pick([col,row]){
    if(!mapOk()||running()||busy||!needsMap())return;
    changed=true;
    if(f.tab==='band'&&f.move==='moving'&&f.pick==='end'){
      f.end=col;q('end').value=col;
    }else{
      f.col=col;q('col').value=col;
      if(q('row')){f.row=row;q('row').value=row}
    }
    updateForm();
  }
  function updateForm(){
    if(!active())return;
    let p=null;invalid='';
    try{p=plan()}catch(err){invalid=err.message}
    const blocked=busy||running()||!current();
    show('apply',running()?'天气控制中':action(p));
    q('apply').disabled=blocked||!p||needsMap()&&!mapOk();
    top('natural').disabled=running()?busy||task.stopping:blocked;
    q('fields').inert=busy||running();
    host.querySelector('.wx-nav').inert=busy||running();
    const warning=reading?.weather?.forced>0&&!running()&&p&&!['clear','fire_rain','tornado'].includes(p.kind)&&!(p.kind==='climate'&&p.weather==null)&&!(p.kind==='lightning'&&!p.seconds);
    if(warning)q('apply').disabled=true;
    const rule=running()?'切换页面不会停止任务。切换存档后自动停止。':
      !reading?'读取当前地图后可设置天气。':warning?'检测到其他强度覆盖，请先恢复自然天气。':
      invalid||(needsMap()&&!mapOk()?'需要读取本局地图才能选点。':hint(p));
    q('rule').classList.toggle('wx-error',!!(invalid||warning)&&!running()&&!!reading);
    show('rule',rule);
    const drawPlan=running()&&match(task,reading)?task.plan:p;
    // Draw the actual trajectories. Numbered pins overlap for narrow volleys.
    view?.update(drawPlan?.kind==='fire_rain'?[]:points(drawPlan));
    const maps=drawPlan&&['fire_rain','tornado','band'].includes(drawPlan.kind);
    q('canvas').dataset.pick=String(!!maps&&!blocked);
    show('dims',grid?grid.width+' × '+grid.height+(center?' · 黄点为矮人':''):'');
  }
  function status(){
    if(!active())return;
    const r=reading?.weather;
    let k=r?.kind;
    const name=!r?'未连接':k==='clear'?'晴天':k==='changing'?'降水切换中':intensity(k==='snow',r.level);
    const mainIcon=q('main-icon');
    const art=k==='clear'?'sunny':k==='changing'?'normal':k||'sunny';
    if(mainIcon.dataset.wxArt!==art){mainIcon.innerHTML=glyph(art);mainIcon.dataset.wxArt=art}
    show('state',name);
    show('current-climate',r?climates[r.climate]:'—');
    show('region',r?.region||'');
    show('clock-label',k==='clear'?'下次自然降水':'当前阶段剩余');
    show('clock',r?(running()&&(task.plan?.kind==='sunny'||task.plan?.kind==='climate'&&task.plan?.weather===0)?'已锁定':time(k==='clear'?r.timer:r.phase)):'—');
    show('forced',!r?'—':r.forced?'固定 '+r.forced+' 档':'自然');
    show('flash',reading?.lightning===1?'天空闪光中':task?.plan?.kind==='lightning'&&task.emitted?'已闪光 '+task.emitted+' 次':'');
    const t=task,progress=running();
    q('stop').hidden=!progress;
    q('stop').disabled=busy||!!t?.stopping;
    show('stop',t?.stopping?'正在停止…':t?.waiting?'取消触发':t?.plan?.kind==='tornado'?'停止补充':t?.plan?.kind==='fire_rain'?'停止后续':'停止并恢复');
    show('job-title',notice?'操作提示':stageError?'天气状态不可用':t?.title||(r?(r.forced?'已有强度覆盖':'当前未锁定'):'天气控制'));
    show('remaining',!progress?'':t.stopping?'停止中':t.waiting?t.waiting+' 秒后触发':t.starting?'核对中':t.remaining!=null?'剩余 '+time(t.remaining):'已运行 '+time(t.elapsed));
    show('message',notice||stageError||((progress&&t.emitted?(t.plan?.kind==='lightning'?'已闪光 '+t.emitted+' 次':t.plan?.kind==='fire_rain'?'已核实下落 '+t.emitted+' 枚':'已核对 '+t.emitted+' 次')+' · ':'')+(t?.waiting?'现在可以切回游戏。倒计时结束后会再次核对当前地图。':t?.message||(r?(r.forced?'如需清除固定强度，点击「恢复自然」。':'按游戏自然规则变化。'):'正在读取本局天气…'))));
    host.querySelector('.wx-job').dataset.tone=notice||stageError||t?.failed?'error':progress?'active':'normal';
    updateForm();
  }
  function discardMap(message){
    mapRev++;view?.destroy();view=null;grid=null;center=null;
    if(!active())return;
    q('canvas').hidden=true;q('empty').hidden=false;q('map-tools').hidden=q('map-status').hidden=true;
    show('empty',message);
  }
  async function loadMap(s){
    const rev=++mapRev;
    const valid=()=>rev===mapRev&&active()&&match(reading,s);
    try{
      const layers=await invoke('map_scan',{});
      if(!valid())return;
      if(!layers?.ok||!match(s,layers)||!layers.signature||layers.width!==s.width||layers.height!==s.height||
         layers.cells!==layers.width*layers.height||!['front','w2','water'].every(k=>Array.isArray(layers[k])&&layers[k].length===layers.cells))
        throw Error(layers?.error||'地图与天气不在同一局，请重新刷新。');
      view?.destroy();
      grid=layers;
      const villagers=(grid.dwarves||[]).filter(d=>validInt(d.col,0,s.width-1)&&validInt(d.row,0,s.height-1));
      center=villagers.length?[Math.round(villagers.reduce((a,d)=>a+d.col,0)/villagers.length),Math.round(villagers.reduce((a,d)=>a+d.row,0)/villagers.length)]:null;
      if(center&&!changed){
        f.col=center[0];f.row=Math.max(0,center[1]-6);
        f.end=f.col<s.width/2?Math.min(s.width-1,f.col+40):Math.max(0,f.col-40);
      }
      q('home').disabled=!center;
      view=window.CTWDirectorMap({canvas:q('canvas'),grid,terrain:grid,mapPalette,mapViewport,prefix:'wx',overlay,onPick:pick});
      fields();
    }catch(e){
      if(valid())discardMap(String(e.message||e)+' 可点击「刷新天气」重试。');
    }finally{if(active())updateForm()}
  }

  function fromPlan(p){
    if(!p)return;
    const data={};
    switch(p.kind){
      case 'clear':data.tab='sky';data.sky='sunny';data.style='once';break;
      case 'rain':case 'snow':case 'sunny':
        data.tab='sky';data.sky=p.kind;data.style=p.seconds==null?'once':p.seconds===0?'lock':'time';break;
      case 'climate':
        data.tab='climate';data.climate=p.climate;data.climateMode=p.weather==null?'only':'linked';
        if(p.weather>0)data.level=p.weather;
        data.climateStyle=p.seconds===0?'lock':'time';break;
      case 'band':
        data.tab='band';data.band=p.snow?'snow':'rain';data.move=p.speed?'moving':'fixed';
        if(p.speed){data.speed=Math.abs(p.speed);data.end=p.end_col}
        data.bandStyle=p.seconds===0?'lock':'time';break;
      case 'lightning':case 'tornado':case 'fire_rain':
        data.tab='special';data.special=p.kind;
        if(p.kind==='lightning'){data.flashMode=p.seconds?'time':'once';data.flashCount=p.count;}
        if(p.kind==='tornado'){data.tornadoMode=p.seconds?'time':'once';data.tornadoCount=p.count}
        if(p.kind==='fire_rain')data.fireCount=p.count;
        if(p.interval_ms)data.interval=p.interval_ms;
        break;
    }
    for(const key of ['level','col','row','width'])if(Number.isInteger(p[key]))data[key]=p[key];
    if(p.seconds)data[data.tab==='special'?'specialSeconds':'seconds']=p.seconds;
    Object.assign(f,data);changed=true;
  }
  function setTask(next){
    const started=next?.running&&next?.id!==task?.id;
    const ended=task?.running&&!next?.running;
    task=next||null;
    if(started){fromPlan(task.plan);fields()}
    if(ended)history().catch(()=>{});
  }
  function schedule(){
    clearTimeout(clock);
    if(active())clock=setTimeout(()=>update(false),task?.waiting?450:running()?700:2600);
  }
  function closeReview(){
    pendingDialog?.closest('.dialog-overlay')?.remove();pendingDialog=null;
  }
  function clearSession(text){
    closeReview();reading=null;ownerKey='';changed=false;f=normal();
    discardMap(text);stageError=text;
  }
  async function update(force=false){
    if(!active()||busy)return;
    const c=connection(),key=[c.pid,c.build,c.world_session,c.connected,c.issue,!!c.read_only_build].join('/');
    const different=key!==connectionKey;
    if(!force&&!different&&(pending||Date.now()-lastFetch<400)){schedule();return}
    if(different){
      connectionKey=key;notice='';pending=null;
      if(reading&&(!writable()||reading.pid!==c.pid||c.world_session&&c.world_session!==reading.world_session)){
        clearSession('世界已变化，正在核对…');task=null;
      }
    }
    if(!writable()||c.issue==='world_pending'){
      const message=!c.connected||c.issue==='world_pending'?c.reason||'请先在游戏中打开存档。':
        '天气控制适用于 Steam 27594712，请在可编辑的单人世界中使用。';
      clearSession(message);task=null;status();schedule();return;
    }
    const token={};pending=token;
    const valid=()=>pending===token&&active()&&!busy&&key===connectionKey;
    try{
      const s=await invoke('read_weather_control',{});
      if(!valid())return;
      if(!usable(s)){
        clearSession(s?.error||'当前天气与游戏连接不一致，请重新读取。');
        setTask(s?.task);return;
      }
      const newOwner=ownerKey!==s.world_session||!match(s,reading);
      if(newOwner){
        closeReview();discardMap('正在读取本局地图…');changed=false;f=normal();
        f.col=Math.floor(s.width/2);f.row=Math.floor(s.height/3);f.width=Math.min(s.width,24);
        f.end=Math.min(s.width-1,f.col+40);ownerKey=s.world_session;notice='';task=null;
      }
      if(s.sequence!==sequence)closeReview();
      sequence=s.sequence;reading=s;stageError='';
      if(newOwner)fields();
      setTask(s.task);
      if(newOwner||force)loadMap(s);
    }catch(e){
      if(valid())clearSession(String(e.message||e));
    }finally{
      if(pending===token&&active()){pending=null;lastFetch=Date.now();status();schedule()}
    }
  }

  function describe(p){
    const area=points(p),xs=area.map(([x])=>x);
    const span=p.kind==='lightning'?'全图天空闪光':p.kind==='fire_rain'?
      '第 '+(xs.length>1?xs[0]+' – '+xs.at(-1):xs[0])+' 列 · 从第 '+fireTop(p)+' 行落到第 '+p.row+' 行 · '+area.length+' 处落点':
      area.map(q=>'('+q.join(', ')+')').join('、');
    const duration=p.seconds?' · '+(p.kind==='lightning'?'先闪光 '+p.count+' 次后持续 ':'维持 ')+p.seconds+' 秒':'';
    return span+duration+(p.interval_ms&&p.count>1?' · 间隔 '+p.interval_ms+' 毫秒':'');
  }
  async function send(p,reviewed=false,leadSeconds=0){
    if(!current()||busy||running()||!p)return;
    const danger=['lightning','tornado','fire_rain'].includes(p.kind);
    if(p.kind!=='natural'&&needsMap()&&!mapOk())return;
    if(danger&&!reviewed){
      const target=owner(reading),gen=sequence;
      dialog('确认'+labels[p.kind],'<p><b>'+escape(action(p))+'</b></p><p class="wx-confirm-coords">'+escape(describe(p))+
        '</p><p>'+escape(p.kind==='fire_rain'?(buried(p)?'轨迹经过前景方块，可能被遮挡。':'将游戏镜头移到预览范围附近，观察火球尾迹。'):hint(p))+'</p>'+(p.kind==='lightning'&&!p.seconds?'':'<p class="wx-danger">可能伤害居民或改变地形，已发生的效果无法撤销。建议先备份存档。</p>')+
        '<label class="wx-lead">留出切回游戏的时间<select id="wx-lead"><option value="3">3 秒后触发</option><option value="5">5 秒后触发</option><option value="0">立即触发</option></select></label>'+
        '<div class="wx-confirm"><button class="btn" data-action="close-dialog">取消</button>'+
        '<button type="button" class="btn danger-outline" id="wx-confirm">确认触发</button></div>');
      const btn=pendingDialog=document.getElementById('wx-confirm');
      btn.onclick=()=>{
        if(!btn.isConnected||btn.disabled||pendingDialog!==btn)return;
        const lead=Number(document.getElementById('wx-lead')?.value);
        if(![0,3,5].includes(lead))return;
        btn.disabled=true;closeReview();
        if(!match(target,reading)||gen!==sequence||!current()||JSON.stringify(p)!==JSON.stringify(preview())){
          notice='地图或设置已改变，请重新核对。';status();return;
        }
        send(p,true,lead);
      };
      return;
    }
    await request('start_weather_control',{...owner(reading),plan:p,confirmed:reviewed,sequence,...(danger?{lead_seconds:leadSeconds}:{})});
  }
  async function request(cmd,args){
    if(!active()||busy)return;
    const el=host;
    pending=null;clearTimeout(clock);
    busy=true;notice='';status();
    try{
      const r=await invoke(cmd,args);
      if(!active()||el!==host)return;
      if(!r?.ok||!r.task||!Number.isSafeInteger(r.sequence)||r.sequence!==r.task.id||
        (cmd==='start_weather_control'?r.sequence!==args.sequence+1||!match(args,r.task):r.task.id!==args.id)){
        throw Error(r?.error||'未能核实天气操作，请刷新后查看游戏。');
      }
      sequence=r.sequence;setTask(r.task);
    }catch(e){
      if(active()&&el===host)notice=String(e.message||e);
    }finally{
      if(el===host){
        busy=false;status();lastFetch=0;
        update(false);
      }
    }
  }
  function select(e){
    const btn=e.target.closest('button');if(!btn||btn.disabled||busy)return;
    if(btn.id==='wx-stop'){
      if(running()&&!task.stopping)request('stop_weather_control',{id:task.id});return;
    }
    if(btn.id==='wx-home'){
      if(center)view?.focus(center);return;
    }
    if(running())return;
    if(btn.id==='wx-apply'){send(preview());return;}
    if(btn.dataset.wxTab){f.tab=btn.dataset.wxTab}
    else if(btn.dataset.wxKey){
      const key=btn.dataset.wxKey;
      f[key]=['level','climate'].includes(key)?Number(btn.dataset.val):btn.dataset.val;
      if(key==='move'&&f.move==='fixed')f.pick='start';
      if(key==='move'&&f.move==='moving'&&f.col===f.end)f.end=f.col>size().w/2?0:size().w-1;
    }else return;
    if(f.tab==='band'&&f.width<4)f.width=Math.min(4,size().w);
    notice='';fields();status();
  }
  function number(e){
    const k=e.target.dataset.wxNumber;if(!k||busy||running())return;
    f[k]=e.target.valueAsNumber;
    if(['col','row','end'].includes(k))changed=true;
    notice='';status();
  }
  function mount(next){
    if(!next)return;
    host=next;host.innerHTML=layout();fields();
    host.onclick=select;host.oninput=number;
    top('natural').onclick=()=>running()?q('stop').click():send({kind:'natural'});
    top('refresh').onclick=async()=>{
      const el=host;if(!el||busy)return;
      notice='';top('refresh').disabled=true;
      try{await refresh();if(el===host)await update(true)}
      finally{if(host===el)top('refresh').disabled=false}
    };
    status();update();
  }
  function leave(){
    if(!host)return;
    closeReview();clearTimeout(clock);pending=null;view?.destroy();view=null;mapRev++;
    host.onclick=host.oninput=null;host=null;busy=false;reading=null;task=null;grid=null;center=null;
    connectionKey=ownerKey=notice=stageError='';lastFetch=0;changed=false;f=normal();
  }
  return {mount,leave,update};
};
