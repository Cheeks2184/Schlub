(()=>{"use strict";const $=(s,r=document)=>r.querySelector(s),st=JSON.parse($("#__STATE__").textContent);
const el=(t,p={},...c)=>{const n=Object.assign(document.createElement(t),p);n.append(...c);return n};
/* header drawer */
const mb=$('[aria-controls="drawer"]'),dr=$("#drawer");mb.addEventListener("click",()=>{const o=dr.hidden;dr.hidden=!o;mb.setAttribute("aria-expanded",String(o));o&&$("a",dr).focus()});
document.addEventListener("keydown",e=>{if(e.key==="Escape"){dr.hidden=!0;mb.setAttribute("aria-expanded","false")}});
document.addEventListener("click",e=>{if(!dr.hidden&&!dr.contains(e.target)&&!mb.contains(e.target))dr.hidden=!0});
/* article tools */
document.addEventListener("click",e=>{const b=e.target.closest("[data-act]");if(!b)return;const a=b.dataset.act;
if(a==="save"){const on=b.getAttribute("aria-pressed")!=="true";b.setAttribute("aria-pressed",String(on));$("span",b).textContent=on?"Saved":"Save"}
if(a==="share"){const p=$("#share");p.hidden=!p.hidden;b.setAttribute("aria-expanded",String(!p.hidden))}
if(a==="copy"){b.textContent="Link copied";try{navigator.clipboard.writeText(location.href).catch(()=>{})}catch{}}});
/* consent */
document.querySelectorAll("[data-ck]").forEach(b=>b.addEventListener("click",()=>$('[aria-label="Cookie choices"]').remove()));
/* comments: the list comes back from the community service */
const mc=$("#moreCmts");mc.addEventListener("click",()=>{mc.disabled=!0;mc.textContent="Loading…";setTimeout(()=>{const l=$("#cmts");st.comments.next.forEach(c=>l.append(el("li",{},el("b",{textContent:c.u}),el("i",{textContent:c.t}),el("p",{textContent:c.b}))));mc.remove()},650)});
/* newsletter */
const f=$("#nl");f.addEventListener("submit",e=>{e.preventDefault();const i=$("input",f),m=$('[role="status"]',f);if(!/^\S+@\S+\.\S+$/.test(i.value)){m.textContent="Please enter a valid email address.";i.setAttribute("aria-invalid","true");return}const b=$("button",f);b.disabled=!0;setTimeout(()=>{f.replaceChildren(el("p",{textContent:"Nearly there. We have sent a confirmation link to "+i.value+"."}))},900)});
})();
