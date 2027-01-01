// LineView client, K. Dahl 2011
var names=["L21","L22","L23","L24"],cur=0,sh=1;
var out=[[9100,12300,12640,9800,12710,12480,2450],[17200,20900,19100,21400,18800,17600,3212],[8900,9700,8850,7300,5316,0,0],[6200,6900,6840,3000,0,0,0]];
function $(i){return document.getElementById(i)}
function lvStart(){lvDraw()}
function lvDraw(){var c=$("cv").getContext("2d"),d=out[cur],m=Math.max.apply(null,d);c.fillStyle="#1e1f20";c.fillRect(0,0,700,200);c.font="11px Arial";
for(var i=1;i<=3;i++){c.strokeStyle="#444";c.beginPath();c.moveTo(50,175-i*48);c.lineTo(690,175-i*48);c.stroke();c.fillStyle="#999";c.fillText(Math.round(m*i*48/155),6,179-i*48)}
for(i=0;i<d.length;i++){var h=d[i]/m*155;c.fillStyle="#f90";c.fillRect(62+i*90,175-h,62,h);c.fillStyle="#ccc";c.fillText((sh==1?6+i:sh==2?14+i:(22+i)%24)+":00",78+i*90,191)}}
function lvSel(n){cur=n;var r=$("lines").rows;for(var i=1;i<r.length;i++)r[i].className=(i==n+1)?"sel":"";$("cl").innerHTML=names[n];lvDraw()}
function lvShift(n){sh=n;for(var i=1;i<4;i++)$("sh"+i).className="tab"+(i==n?" tabon":"");var k=[["252 698","1 h 47","1.17 %"],["281 340","0 h 52","0.94 %"],["197 055","2 h 08","1.31 %"]][n-1];for(i=0;i<3;i++)$("k"+(i+1)).innerHTML=k[i]}
function lvRefresh(){var b=event.srcElement;b.innerHTML="...";setTimeout(function(){b.innerHTML="Refresh";frames["alarms"].location.reload()},500)}
function lvNote(){$("nm").innerHTML="saving";setTimeout(function(){$("nm").innerHTML="Note saved 13:20"},600)}
