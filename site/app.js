const documentElement = document.documentElement;
const progress = document.querySelector(".reading-progress span");
const frame = document.querySelector(".kinetic-frame");
const stageNumber = document.querySelector(".frame-stage-number");
const stageLabel = document.querySelector(".frame-stage-label");
const steps = [...document.querySelectorAll(".story-step")];
const navigationLinks = [...document.querySelectorAll(".site-header nav a")];
const heroCompiler = document.querySelector(".hero-compiler");
const heroStageNumber = document.querySelector(".compiler-stage-number");
const heroPhaseTitle = document.querySelector(".compiler-phase-title");
const heroPhaseCopy = document.querySelector(".compiler-phase-copy");
const heroStageButtons = [...document.querySelectorAll("[data-hero-step]")];
const heroReplay = document.querySelector("[data-hero-replay]");
const heroMotionPreference = window.matchMedia("(prefers-reduced-motion: reduce)");

const heroPhases = [
  {
    title: "Corpus indexed",
    copy: "Canonical files retain their exact byte identity.",
  },
  {
    title: "Roots committed",
    copy: "Independent hashes bind source identity and semantic structure.",
  },
  {
    title: "Context packed",
    copy: "Selected evidence is source-verified and fitted beneath the token budget.",
  },
];

let heroTimers = [];

function clearHeroSequence() {
  for (const timer of heroTimers) window.clearTimeout(timer);
  heroTimers = [];
}

function setHeroPhase(phase) {
  if (!heroCompiler) return;
  const boundedPhase = Math.min(heroPhases.length - 1, Math.max(0, phase));
  const content = heroPhases[boundedPhase];
  heroCompiler.dataset.heroPhase = String(boundedPhase);
  heroStageNumber.textContent = `${String(boundedPhase + 1).padStart(2, "0")} / 03`;
  heroPhaseTitle.textContent = content.title;
  heroPhaseCopy.textContent = content.copy;
  for (const button of heroStageButtons) {
    button.setAttribute("aria-pressed", String(Number(button.dataset.heroStep) === boundedPhase));
  }
}

function playHeroSequence() {
  clearHeroSequence();
  setHeroPhase(0);
  if (heroMotionPreference.matches) {
    setHeroPhase(2);
    return;
  }
  heroTimers = [
    window.setTimeout(() => setHeroPhase(1), 1700),
    window.setTimeout(() => setHeroPhase(2), 3400),
  ];
}

if (heroCompiler) {
  for (const button of heroStageButtons) {
    button.addEventListener("click", () => {
      clearHeroSequence();
      setHeroPhase(Number(button.dataset.heroStep));
    });
  }
  heroReplay.addEventListener("click", playHeroSequence);
  if (heroMotionPreference.matches) {
    setHeroPhase(2);
  } else {
    window.setTimeout(playHeroSequence, 900);
  }
  heroMotionPreference.addEventListener("change", (event) => {
    if (event.matches) {
      clearHeroSequence();
      setHeroPhase(2);
    }
  });
}

requestAnimationFrame(() => documentElement.classList.add("is-ready"));

let progressTicking = false;

function updateReadingProgress() {
  const scrollRange = documentElement.scrollHeight - window.innerHeight;
  const ratio = scrollRange > 0 ? Math.min(1, Math.max(0, window.scrollY / scrollRange)) : 0;
  progress.style.transform = `scaleX(${ratio})`;
  progressTicking = false;
}

window.addEventListener(
  "scroll",
  () => {
    if (!progressTicking) {
      requestAnimationFrame(updateReadingProgress);
      progressTicking = true;
    }
  },
  { passive: true },
);

updateReadingProgress();

function setStage(step) {
  const stage = Number(step.dataset.stage);
  frame.dataset.stage = String(stage);
  stageNumber.textContent = `${String(stage + 1).padStart(2, "0")} / ${String(steps.length).padStart(2, "0")}`;
  stageLabel.textContent = step.dataset.label;
  for (const candidate of steps) {
    candidate.classList.toggle("is-active", candidate === step);
  }
}

const stageObserver = new IntersectionObserver(
  (entries) => {
    const visible = entries
      .filter((entry) => entry.isIntersecting)
      .sort((left, right) => right.intersectionRatio - left.intersectionRatio)[0];
    if (visible) setStage(visible.target);
  },
  { rootMargin: "-30% 0px -30% 0px", threshold: [0.2, 0.45, 0.7] },
);

for (const step of steps) stageObserver.observe(step);

const sectionObserver = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      for (const link of navigationLinks) {
        link.classList.toggle("is-current", link.hash === `#${entry.target.id}`);
      }
    }
  },
  { rootMargin: "-20% 0px -68% 0px" },
);

for (const id of ["mechanism", "evidence", "protocol"]) {
  const section = document.getElementById(id);
  if (section) sectionObserver.observe(section);
}

async function copyText(text) {
  if (navigator.clipboard && window.isSecureContext) {
    await navigator.clipboard.writeText(text);
    return;
  }
  const temporary = document.createElement("textarea");
  temporary.value = text;
  temporary.setAttribute("readonly", "");
  temporary.style.position = "fixed";
  temporary.style.opacity = "0";
  document.body.append(temporary);
  temporary.select();
  document.execCommand("copy");
  temporary.remove();
}

for (const button of document.querySelectorAll("[data-copy]")) {
  button.addEventListener("click", async () => {
    try {
      await copyText(button.dataset.copy);
      button.classList.add("is-copied");
      window.setTimeout(() => button.classList.remove("is-copied"), 1800);
    } catch {
      button.querySelector(".copy-default").textContent = "Select the command";
    }
  });
}
