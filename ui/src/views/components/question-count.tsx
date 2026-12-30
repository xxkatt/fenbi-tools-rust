import { Radio, RadioChangeEvent, Modal, Button } from "antd";
import * as React from "react";

export const QuestionCount = (props: {
  onChange?: ((e: number) => void) | undefined;
}) => {
  const { onChange } = props;
  const [open, setOpen] = React.useState<boolean>(false);
  const [currentIndex, setCurrentIndex] = React.useState<number>(-1);

  const onRadioChange = (e: RadioChangeEvent) => {
    setCurrentIndex(e.target.value);
  };

  const onCancel = () => {
    setOpen(false);
  };

  return (
    <>
      <Button
        size="small"
        type="text"
        style={{ fontSize: 11, opacity: 0.72, padding: "0 6px" }}
        onClick={() => setOpen(true)}
      >
        每组题量
      </Button>
      <Modal
        open={open}
        centered
        width="calc(100% - 24px)"
        style={{ maxWidth: 320 }}
        title="每组出题数量"
        okText="确定"
        cancelText="取消"
        okButtonProps={{ disabled: currentIndex < 0 }}
        onOk={() => {
          if (currentIndex > -1) {
            onChange && onChange(currentIndex);
            onCancel();
          }
        }}
        onCancel={onCancel}
      >
        <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          <span style={{ opacity: 0.75, fontSize: 12 }}>
            选择每次练习的默认题量（不会覆盖历史未完成练习）
          </span>
          <Radio.Group
            size="small"
            value={currentIndex > -1 ? currentIndex : undefined}
            onChange={onRadioChange}
            style={{ display: "flex", flexWrap: "wrap", gap: 4 }}
          >
            {[5, 10, 15, 20, 25, 30, 35, 40].map((count) => (
              <Radio.Button key={count} value={count}>
                {count} 题
              </Radio.Button>
            ))}
          </Radio.Group>
        </div>
      </Modal>
    </>
  );
};
