import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function FoxtrotPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("foxtrot.title0")}>{t("foxtrot.body0")}</Card>
    <Card title={t("foxtrot.title1")}>{t("foxtrot.body1")}</Card>
    <Card title={t("foxtrot.title2")}>{t("foxtrot.body2")}</Card>
    <Card title={t("foxtrot.title3")}>{t("foxtrot.body3")}</Card>
  );
}
