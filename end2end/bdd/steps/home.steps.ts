import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, GrammarPage } from "../../pages";
import {
  readStoredUser,
  seedTypicalUserState,
  writeStoredUser,
} from "../../shots/seed.ts";
import { chartLabelGeometry } from "./home.steps-part-a.ts";
import "./home.steps-part-a.ts";
import { assertNoOverlaps } from "./home.steps-part-b.ts";
import "./home.steps-part-b.ts";
import "./home.steps-part-c.ts";
import { jlptArrowTransform } from "./home.steps-part-d.ts";
import "./home.steps-part-d.ts";
import "./home.steps-part-e.ts";
export type { ChartBox }; // used by split siblings (uwuwu#3493)








interface ChartBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
}


















































