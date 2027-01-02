import type { ShotScenario } from "../scenario.ts";
import { accessConnectionsScenario } from "./access-connections.ts";
import { accessConnectionsEmptyScenario } from "./access-connections-empty.ts";
import { accessConnectionsErrorScenario } from "./access-connections-error.ts";
import { accessConsentScenario } from "./access-consent.ts";
import { accessConsentErrorScenario } from "./access-consent-error.ts";
import { acquaintanceCounterSlideScenario } from "./acquaintance-counter-slide.ts";
import { consentScenario } from "./consent.ts";
import { counterScoringScenario } from "./counter-scoring.ts";
import { countersDetailScenario } from "./counters-detail.ts";
import { countersLessonScenario } from "./counters-lesson.ts";
import { countersScenario } from "./counters.ts";
import { examplesScenario } from "./examples.ts";
import { feedbackFormScenario } from "./feedback-form.ts";
import { grammarDetailScenario } from "./grammar-detail.ts";
import { grammarPageScenario } from "./grammar-page.ts";
import { homeNewCardsScenario } from "./home-new-cards.ts";
import { homeAccuracyChartScenario } from "./home-accuracy-chart.ts";
import { homeJlptDetailsScenario } from "./home-jlpt-details.ts";
import { homeScenario } from "./home.ts";
import { homeStudiedExamplesScenario } from "./home-studied-examples.ts";
import { jftCardScenario } from "./jft-card.ts";
import { kanjiScenario } from "./kanji.ts";
import { lessonKanjiTriadScenario } from "./lesson-kanji-triad.ts";
import { kanjiDetailScenario } from "./kanji-detail.ts";
import { lessonAcquaintanceGrammarScenario } from "./lesson-acquaintance-grammar.ts";
import { lessonCardReversedScenario } from "./lesson-card-reversed.ts";
import { lessonEmptyScenario } from "./lesson-empty.ts";
import { lessonGrammarMutatedScenario } from "./lesson-grammar-mutated.ts";
import { lessonGrammarQuizScenario } from "./lesson-grammar-quiz.ts";
import { lessonAcquaintanceKanjiScenario } from "./lesson-acquaintance-kanji.ts";
import { lessonAcquaintanceWordScenario } from "./lesson-acquaintance-word.ts";
import { lessonAcquaintanceWordReadingScenario } from "./lesson-acquaintance-word-reading.ts";
import { lessonAcquaintanceLongTranslationsScenario } from "./lesson-acquaintance-long-translations.ts";
import { lessonAudioRecallScenario } from "./lesson-audio-recall.ts";
import { lessonExampleAudioScenario } from "./lesson-example-audio.ts";
import { lessonPhraseListenScenario } from "./lesson-phrase-listen.ts";
import { lessonCounterPackScenario } from "./lesson-counter-pack.ts";
import { lessonExampleRecallScenario } from "./lesson-example-recall.ts";
import { lessonExampleScenario } from "./lesson-example.ts";
import { lessonReviewBodyScenario } from "./lesson-review-body.ts";
import { lessonWordQuizScenario } from "./lesson-word-quiz.ts";
import { lessonUnificationScenario } from "./lesson-unification.ts";
import { lessonYesnoResultScenario } from "./lesson-yesno-result.ts";
import { listsEmptyScenario } from "./lists-empty.ts";
import { loginOauthErrorScenario } from "./login-oauth-error.ts";
import { loginScenario } from "./login.ts";
import { onboardingImportProgressScenario } from "./onboarding-import-progress.ts";
import { onboardingStepsScenario } from "./onboarding-steps.ts";
import { phraseDashRunScenario } from "./phrase-dash-run.ts";
import { profileScenario } from "./profile.ts";
import { recoveryBannerScenario } from "./recovery-banner.ts";
import { setsScenario } from "./sets.ts";
import { tokenPopupScenario } from "./token-popup.ts";
import { tokenPopupAddScenario } from "./token-popup-add.ts";
import { wordExamplesScenario } from "./word-examples.ts";
import { wordsAddScenario } from "./words-add.ts";
import { wordsGridScenario } from "./words-grid.ts";
import { wordsScenario } from "./words.ts";

/**
 * The browser-side implementations of the catalog.
 *
 * The metadata lives in `shots/inventory.generated.ts` (generated from `end2end/documentation/inventory.toml`) — this map only adds the
 * steps that reach the screen.
 */
export const implementations: Record<string, ShotScenario> = {
  [homeScenario.id]: homeScenario,
  [wordExamplesScenario.id]: wordExamplesScenario,
  [wordsScenario.id]: wordsScenario,
  [lessonKanjiTriadScenario.id]: lessonKanjiTriadScenario,
  [kanjiDetailScenario.id]: kanjiDetailScenario,
  [lessonExampleScenario.id]: lessonExampleScenario,
  [lessonExampleRecallScenario.id]: lessonExampleRecallScenario,
  [counterScoringScenario.id]: counterScoringScenario,
  [homeNewCardsScenario.id]: homeNewCardsScenario,
  [homeAccuracyChartScenario.id]: homeAccuracyChartScenario,
  [homeJlptDetailsScenario.id]: homeJlptDetailsScenario,
  [homeStudiedExamplesScenario.id]: homeStudiedExamplesScenario,
  [feedbackFormScenario.id]: feedbackFormScenario,
  [tokenPopupScenario.id]: tokenPopupScenario,
  [recoveryBannerScenario.id]: recoveryBannerScenario,
  [tokenPopupAddScenario.id]: tokenPopupAddScenario,
  [jftCardScenario.id]: jftCardScenario,
  [lessonAcquaintanceGrammarScenario.id]: lessonAcquaintanceGrammarScenario,
  [lessonAcquaintanceKanjiScenario.id]: lessonAcquaintanceKanjiScenario,
  [lessonAcquaintanceWordScenario.id]: lessonAcquaintanceWordScenario,
  [lessonAcquaintanceWordReadingScenario.id]:
    lessonAcquaintanceWordReadingScenario,
  [lessonAcquaintanceLongTranslationsScenario.id]:
    lessonAcquaintanceLongTranslationsScenario,
  [lessonUnificationScenario.id]: lessonUnificationScenario,
  [lessonReviewBodyScenario.id]: lessonReviewBodyScenario,
  [lessonWordQuizScenario.id]: lessonWordQuizScenario,
  [lessonYesnoResultScenario.id]: lessonYesnoResultScenario,
  [lessonCounterPackScenario.id]: lessonCounterPackScenario,
  [countersLessonScenario.id]: countersLessonScenario,
  [grammarPageScenario.id]: grammarPageScenario,
  [countersDetailScenario.id]: countersDetailScenario,
  [wordsGridScenario.id]: wordsGridScenario,
  [onboardingImportProgressScenario.id]: onboardingImportProgressScenario,
  [phraseDashRunScenario.id]: phraseDashRunScenario,
  [profileScenario.id]: profileScenario,
  [grammarDetailScenario.id]: grammarDetailScenario,
  [wordsAddScenario.id]: wordsAddScenario,
  [loginScenario.id]: loginScenario,
  [loginOauthErrorScenario.id]: loginOauthErrorScenario,
  [consentScenario.id]: consentScenario,
  [accessConsentScenario.id]: accessConsentScenario,
  [accessConsentErrorScenario.id]: accessConsentErrorScenario,
  [accessConnectionsScenario.id]: accessConnectionsScenario,
  [accessConnectionsEmptyScenario.id]: accessConnectionsEmptyScenario,
  [accessConnectionsErrorScenario.id]: accessConnectionsErrorScenario,
  [examplesScenario.id]: examplesScenario,
  [countersScenario.id]: countersScenario,
  [kanjiScenario.id]: kanjiScenario,
  [setsScenario.id]: setsScenario,
  [lessonEmptyScenario.id]: lessonEmptyScenario,
  [listsEmptyScenario.id]: listsEmptyScenario,
  [onboardingStepsScenario.id]: onboardingStepsScenario,
  [acquaintanceCounterSlideScenario.id]: acquaintanceCounterSlideScenario,
  [lessonExampleAudioScenario.id]: lessonExampleAudioScenario,
  [lessonPhraseListenScenario.id]: lessonPhraseListenScenario,
  [lessonAudioRecallScenario.id]: lessonAudioRecallScenario,
  [lessonCardReversedScenario.id]: lessonCardReversedScenario,
  [lessonGrammarMutatedScenario.id]: lessonGrammarMutatedScenario,
  [lessonGrammarQuizScenario.id]: lessonGrammarQuizScenario,
};

export function getImplementation(id: string): ShotScenario {
  const scenario = implementations[id];
  if (!scenario) {
    throw new Error(
      `Unknown scenario "${id}". Known: ${Object.keys(implementations).sort().join(", ")}`,
    );
  }
  return scenario;
}
