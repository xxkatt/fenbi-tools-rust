const path = require("path");
const MinimizerPlugin = require("minimizer-webpack-plugin");
// const { BundleAnalyzerPlugin } = require("webpack-bundle-analyzer");

module.exports = {
  mode: "production",
  entry: {
    main: "./src/views/index.tsx",
  },
  output: {
    path: path.resolve(__dirname, "../web"),
    clean: false,
    filename: "[name].js",
    publicPath: "./",
  },
  // devtool: "eval-source-map",
  devtool: false,
  resolve: {
    extensions: [".json", ".js", ".tsx", ".ts"],
    // modules: [path.resolve(__dirname, "./node_modules")],
  },
  optimization: {
    usedExports: true,
    sideEffects: true,
    // splitChunks: {
    //   chunks: "all",
    //   minSize: 20000,
    //   maxSize: 244000,
    // },
    minimize: true,
    minimizer: [
      new MinimizerPlugin({
        minify: MinimizerPlugin.terserMinify,
      }),
    ],
    // minimizer: [
    //   new TerserPlugin({
    //     extractComments: false,
    //     terserOptions: {
    //       compress: {
    //         drop_console: true,
    //         drop_debugger: true,
    //         pure_funcs: ["console.log"],
    //       },
    //       mangle: true,
    //       format: {
    //         comments: false,
    //       },
    //     },
    //   }),
    // ],
  },
  module: {
    rules: [
      {
        // include: [path.resolve(__dirname, "./views")],
        test: /\.(ts|tsx)$/,
        // loader: "ts-loader",
        use: [
          {
            loader: "ts-loader",
            options: {
              transpileOnly: true,
            },
          },
        ],
        // options: {},
      },
      {
        test: /\.(css|less)$/,
        use: [
          {
            loader: "style-loader",
          },
          {
            loader: "css-loader",
            options: {
              modules: {
                auto: /\.module\.\w+$/i,
              },
            },
          },
          {
            loader: "postcss-loader",
          },
          {
            loader: "less-loader",
          },
        ],
      },
    ],
  },
  performance: {
    hints: false,
  },
  // plugins: [new BundleAnalyzerPlugin({})],
};
