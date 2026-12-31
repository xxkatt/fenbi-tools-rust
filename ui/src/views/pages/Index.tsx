import * as React from "react";
import { Button, Modal, Radio, Select, Spin, message } from "antd";
import { HistoryExercise } from "../types";
import { QuestionCount } from "../components/question-count";
import { CustomTree } from "../components/custom-tree";
import { HistoryCard } from "../components/history-card";
import { useNavigate } from "react-router-dom";
import { useSetting } from "../components/hooks";
import {
  SELECTENUM,
  getCategoryOptions,
  getCategoryRouteConfig,
  isInterviewCategory,
} from "../utils/constant";
import { getVscodeApi } from "../utils/vscodeApi";
import { modifyArrayToTree } from "../utils/modifyArray";
import { useVscodeMessage } from "../hooks/useVscodeMessage";
import { CategoryNode } from "../../shared/types";

const vscode = getVscodeApi();

const careerCategoryOptions = [
  { label: "职测", value: SELECTENUM.SYZC },
  { label: "公基", value: SELECTENUM.SYDW },
];

const templateYearScopeOptions = [
  { label: "不限", value: 0 },
  { label: "近5年", value: 5 },
  { label: "近10年", value: 10 },
];

const isCareerCategory = (category?: string) => {
  return category === SELECTENUM.SYZC || category === SELECTENUM.SYDW;
};

const canShowSmartPaper = (category?: string) => {
  return (
    category === SELECTENUM.XINGCE ||
    category === SELECTENUM.SYZC ||
    category === SELECTENUM.SYDW
  );
};

const canShowErrors = (category?: string) => {
  return (
    category === SELECTENUM.XINGCE ||
    category === SELECTENUM.SYZC ||
    category === SELECTENUM.SYDW
  );
};

const canShowPastPapers = (category?: string) => {
  return Boolean(category) && !isInterviewCategory(category);
};

export const Home = () => {
  const [messageApi, messageHolder] = message.useMessage();
  const [historyList, setHistoryList] = React.useState<HistoryExercise[]>([]);
  const [loading, setLoading] = React.useState(true);
  const [favoriteQuizLocationName, setFavoriteQuizLocationName] =
    React.useState("");
  const [favoriteQuizCoursePrefixes, setFavoriteQuizCoursePrefixes] =
    React.useState<string[]>([]);
  const [smartModalOpen, setSmartModalOpen] = React.useState(false);
  const [smartYearScope, setSmartYearScope] = React.useState(0);

  const [treeData, setTreeData] = React.useState<
    ReturnType<typeof modifyArrayToTree>
  >([]);
  const { setting, setSetting } = useSetting();

  const navigate = useNavigate();

  React.useEffect(() => {
    const category = setting.categoryId || "xingce";
    const categoryConfig = getCategoryRouteConfig(category);
    pageInit({ categoryId: category });
    getHistory({
      count: 15,
      categoryId: categoryConfig.historyCategoryId,
      category,
    });
  }, []);

  const pageInit = (postData?: { categoryId?: string }) => {
    vscode.postMessage({
      command: "pageInit",
      postData,
    });
  };

  const treeClick = (
    e: { id: number | string; name?: string },
    cacheResult: { keypointIds?: Array<number | string>; combineKey?: string },
  ) => {
    const key = e.id;

    setLoading(true);
    if (isInterviewCategory(setting.categoryId)) {
      navigate("/sydwms-detail", {
        state: {
          category: setting.categoryId,
          keypointId: key,
          title: e.name,
          questionIndex: 0,
        },
      });
      return;
    }

    let combineKey: string | null = null;
    const len = cacheResult?.keypointIds?.length || 0;
    if (len > 0 && cacheResult?.keypointIds?.includes(key)) {
      combineKey = cacheResult?.combineKey || "";
    }
    goDetail({ id: Number(key), combineKey: combineKey || "" });
  };

  const onQuestionCountChange = (e: number) => {
    setLoading(true);
    vscode.postMessage({
      command: "changeQuestionCount",
      postData: {
        questionCount: e,
      },
    });
  };

  const goHistory = () => {
    const category = setting.categoryId || "xingce";
    if (isInterviewCategory(category)) return;

    const categoryConfig = getCategoryRouteConfig(category);
    navigate("/history", {
      state: {
        count: 15,
        categoryId: categoryConfig.historyCategoryId,
      },
    });
  };

  const goErrors = () => {
    navigate("/errors", {
      state: {
        category: setting.categoryId || SELECTENUM.XINGCE,
      },
    });
  };

  const goPastPapers = () => {
    navigate("/papers", {
      state: {
        category: setting.categoryId || SELECTENUM.XINGCE,
      },
    });
  };

  const goDetail = ({
    id,
    combineKey,
    type,
    mode,
    smartYearScope,
  }: {
    id?: number;
    combineKey?: string;
    type?: number;
    mode?: "quick" | "smart";
    smartYearScope?: number;
  }) => {
    navigate("/detail", {
      state: {
        id,
        combineKey,
        type,
        mode,
        smartYearScope,
      },
    });
  };

  const openSmartPaperModal = () => {
    setLoading(true);
    vscode.postMessage({
      command: "getUserTemplateInfo",
    });
  };

  const startSmartPaper = () => {
    setSmartModalOpen(false);
    goDetail({
      mode: "smart",
      smartYearScope,
    });
  };

  const getHistory = ({
    count,
    categoryId,
    category,
  }: {
    category?: string;
    count?: number;
    categoryId?: number;
  }) => {
    const currentCategory = category || setting.categoryId;
    if (isInterviewCategory(currentCategory)) {
      setHistoryList([]);
      return;
    }

    const categoryConfig = getCategoryRouteConfig(currentCategory);
    vscode.postMessage({
      command: "history",
      postData: {
        category: currentCategory,
        count,
        categoryId: categoryId || categoryConfig.historyCategoryId,
      },
    });
  };

  const applyCategoryChange = (categoryId: string) => {
    const categoryConfig = getCategoryRouteConfig(categoryId);
    vscode.postMessage({
      command: "changeCategory",
      postData: {
        categoryId,
      },
    });
    pageInit({ categoryId });
    getHistory({
      count: 15,
      categoryId: categoryConfig.historyCategoryId,
      category: categoryId,
    });
    setSetting((prev) => ({ ...prev, categoryId }));
  };

  const onChangeCategory = (e: string) => {
    const nextCategory = e === SELECTENUM.SYZC ? SELECTENUM.SYZC : e;
    applyCategoryChange(nextCategory);
  };

  const currentCategory = setting.categoryId || SELECTENUM.XINGCE;
  const mainCategoryValue = isCareerCategory(currentCategory)
    ? SELECTENUM.SYZC
    : currentCategory;

  useVscodeMessage(
    React.useCallback(
      (incoming) => {
        if (incoming.command === "init") {
          setLoading(false);
          const data = incoming.data as {
            favoriteQuizLocationName?: string;
            favoriteQuizCoursePrefixes?: string[];
            menu?: CategoryNode[] | Record<string, unknown>;
            cacheResult?: {
              keypointIds?: Array<number | string>;
              combineKey?: string;
            };
          };
          setFavoriteQuizLocationName(data.favoriteQuizLocationName || "");
          setFavoriteQuizCoursePrefixes(data.favoriteQuizCoursePrefixes || []);
          const rawMenu = data.menu;
          const menuNodes = Array.isArray(rawMenu)
            ? rawMenu
            : Array.isArray(
                  (rawMenu as { data?: { baseKeypointVOS?: CategoryNode[] } })
                    ?.data?.baseKeypointVOS,
                )
              ? ((rawMenu as { data: { baseKeypointVOS: CategoryNode[] } }).data
                  .baseKeypointVOS)
              : [];
          const _data = modifyArrayToTree(
            menuNodes,
            data.cacheResult || {},
            treeClick,
          );
          setTreeData(_data);
        }
        if (incoming.command === "message") {
          setLoading(false);
          const text = (incoming.data as { message?: string })?.message || "";
          if (text === "修改成功") pageInit({ categoryId: setting.categoryId });
          if (text) messageApi.info(text);
        }
        if (incoming.command === "history") {
          setHistoryList((incoming.data as HistoryExercise[]) || []);
        }
        if (incoming.command === "templateInfo") {
          setLoading(false);
          const data = incoming.data as { yearScope?: number };
          const yearScope = Number(data.yearScope ?? 0);
          setSmartYearScope(
            templateYearScopeOptions.some((item) => item.value === yearScope)
              ? yearScope
              : 0,
          );
          setSmartModalOpen(true);
        }
        if (incoming.command === "cookieUpdated") {
          const category = setting.categoryId || SELECTENUM.XINGCE;
          const categoryConfig = getCategoryRouteConfig(category);
          setLoading(true);
          pageInit({ categoryId: category });
          getHistory({
            count: 15,
            categoryId: categoryConfig.historyCategoryId,
            category,
          });
        }
      },
      [messageApi, setting.categoryId],
    ),
  );

  return (
    <div>
      <Spin tip="加载中..." spinning={loading}>
        <div className="home-page">
          <div className="home-context-row">
            <Select
              size="small"
              options={getCategoryOptions(favoriteQuizCoursePrefixes)}
              value={mainCategoryValue}
              style={{ width: 108 }}
              onChange={onChangeCategory}
            />
            {favoriteQuizLocationName && (
              <span className="home-location-text" title={favoriteQuizLocationName}>
                {favoriteQuizLocationName}
              </span>
            )}
          </div>

          {isCareerCategory(currentCategory) && (
            <div>
              <Radio.Group
                size="small"
                options={careerCategoryOptions}
                optionType="button"
                value={currentCategory}
                onChange={(e) => applyCategoryChange(e.target.value)}
              />
            </div>
          )}

          {(canShowSmartPaper(currentCategory) ||
            canShowPastPapers(currentCategory)) && (
            <div className="home-actions-bar">
              {canShowPastPapers(currentCategory) && (
                <Button
                  size="small"
                  className="home-action-btn"
                  onClick={goPastPapers}
                >
                  历年试卷
                </Button>
              )}
              {canShowSmartPaper(currentCategory) && (
                <>
                  {canShowErrors(currentCategory) && (
                    <>
                      <Button
                        size="small"
                        className="home-action-btn"
                        onClick={goErrors}
                      >
                        错题本
                      </Button>
                      <Button
                        size="small"
                        className="home-action-btn"
                        onClick={() =>
                          navigate("/collections", {
                            state: { category: currentCategory },
                          })
                        }
                      >
                        收藏
                      </Button>
                    </>
                  )}
                  <Button
                    size="small"
                    className="home-action-btn"
                    onClick={() => goDetail({ mode: "quick" })}
                  >
                    快速练习
                  </Button>
                  <Button
                    size="small"
                    className="home-action-btn"
                    onClick={openSmartPaperModal}
                  >
                    智能组卷
                  </Button>
                </>
              )}
            </div>
          )}

          {(currentCategory === SELECTENUM.SHENLUN ||
            currentCategory === SELECTENUM.ZHYYNL) && (
            <div className="home-subtle-note">
              申论交卷及批改需官网会员权限，当前支持读题、参考答案与解析预览。
            </div>
          )}
          {isInterviewCategory(currentCategory) && (
            <div className="home-subtle-note">
              面试完整解析与视频依赖粉笔官网会员权限，非会员仅展示基础题干与部分解析。
            </div>
          )}

          <div className="menu-container">
            {!isInterviewCategory(currentCategory) && (
              <HistoryCard
                onClick={goHistory}
                data={historyList}
                goExercise={(data) => {
                  goDetail({
                    type: 1,
                    combineKey: data?.key,
                  });
                }}
              />
            )}

            <div className="tree-section-header">
              <span className="tree-section-label">专项目录</span>
              {!isInterviewCategory(currentCategory) && (
                <QuestionCount onChange={onQuestionCountChange} />
              )}
            </div>

            {treeData.length > 0 ? (
              <CustomTree treeData={treeData} />
            ) : !loading ? (
              <div className="home-subtle-note">暂无专项目录</div>
            ) : null}
          </div>
        </div>
      </Spin>

      <Modal
        title="智能组卷"
        open={smartModalOpen}
        centered
        width="calc(100% - 24px)"
        style={{ maxWidth: 320 }}
        okText="生成试卷"
        cancelText="取消"
        onOk={startSmartPaper}
        onCancel={() => setSmartModalOpen(false)}
      >
        <div style={{ marginBottom: 10, opacity: 0.78 }}>出题年份</div>
        <Radio.Group
          size="small"
          options={templateYearScopeOptions}
          optionType="button"
          value={smartYearScope}
          onChange={(event) => setSmartYearScope(event.target.value)}
        />
      </Modal>

      {messageHolder}
    </div>
  );
};
